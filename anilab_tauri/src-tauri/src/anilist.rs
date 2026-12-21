use crate::models::{AnimeDetails, AnimeSummary};
use crate::storage::{get_cached_json, set_cached_json};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

const ANILIST_URL: &str = "https://graphql.anilist.co";
const HOME_TTL_SECS: u64 = 600;
const CALENDAR_TTL_SECS: u64 = 3600;
const DETAILS_TTL_SECS: u64 = 1800;

const MEDIA_FIELDS: &str = r#"
id
isAdult
title { english romaji native }
synonyms
coverImage { extraLarge large }
bannerImage
format
status
averageScore
episodes
nextAiringEpisode { episode airingAt }
season
seasonYear
duration
description(asHtml: false)
trailer { id site }
studios(isMain: true) { nodes { name } }
"#;

fn strip_html(raw: Option<&str>) -> Option<String> {
    let text = raw?;
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    let normalized = text
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    for ch in normalized.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    let trimmed = out.trim().to_string();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

fn format_premiered(season: Option<&str>, year: Option<i64>) -> Option<String> {
    match (season, year) {
        (Some(s), Some(y)) => {
            let mut chars = s.to_lowercase();
            if let Some(first) = chars.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            Some(format!("{chars} {y}"))
        }
        (None, Some(y)) => Some(y.to_string()),
        _ => None,
    }
}

fn map_summary(media: &Value, episode_override: Option<i64>, airing_at: Option<i64>) -> Option<AnimeSummary> {
    if media.get("isAdult").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let id = media.get("id")?.as_i64()?;
    let title_obj = media.get("title").unwrap_or(&Value::Null);
    let english = title_obj.get("english").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let romaji = title_obj.get("romaji").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let native = title_obj.get("native").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let title = english.or(romaji).or(native).unwrap_or("").to_string();

    let synonyms = media
        .get("synonyms")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let cover = media.get("coverImage").unwrap_or(&Value::Null);
    let poster_url = cover
        .get("large")
        .and_then(Value::as_str)
        .or_else(|| cover.get("extraLarge").and_then(Value::as_str))
        .map(str::to_string);

    let score = media
        .get("averageScore")
        .and_then(Value::as_f64)
        .map(|v| format!("{:.1}", v / 10.0));

    let next_ep_u64 = media
        .get("nextAiringEpisode")
        .and_then(|n| n.get("episode"))
        .and_then(Value::as_u64);
    let status_str = media.get("status").and_then(Value::as_str);
    let total_eps_u64 = media.get("episodes").and_then(Value::as_u64);

    let latest_released_episode: Option<u32> = match next_ep_u64 {
        Some(n) if n > 1 => Some((n - 1) as u32),
        _ if status_str == Some("FINISHED") => total_eps_u64.map(|e| e as u32),
        _ => None,
    };

    let ep_val = episode_override.or_else(|| {
        latest_released_episode
            .map(i64::from)
            .or_else(|| media.get("episodes").and_then(Value::as_i64))
    });

    Some(AnimeSummary {
        id,
        title,
        romaji_title: romaji.map(str::to_string),
        synonyms,
        poster_url,
        banner_image: media.get("bannerImage").and_then(Value::as_str).map(str::to_string),
        format: media.get("format").and_then(Value::as_str).map(str::to_string),
        score,
        latest_episode: ep_val.map(|v| v.to_string()),
        airing_at,
        premiered: format_premiered(
            media.get("season").and_then(Value::as_str),
            media.get("seasonYear").and_then(Value::as_i64),
        ),
        status: status_str.map(str::to_string),
        episodes: media.get("episodes").and_then(Value::as_i64).map(|v| v as i32),
        latest_released_episode,
        description: strip_html(media.get("description").and_then(Value::as_str)),
    })
}

fn map_details(media: &Value) -> Option<AnimeDetails> {
    let summary = map_summary(media, None, None)?;
    let title_obj = media.get("title").unwrap_or(&Value::Null);
    let cover = media.get("coverImage").unwrap_or(&Value::Null);
    let poster_url = cover
        .get("extraLarge")
        .and_then(Value::as_str)
        .or_else(|| cover.get("large").and_then(Value::as_str))
        .map(str::to_string);

    let trailer_url = media.get("trailer").and_then(|tr| {
        let site = tr.get("site")?.as_str()?.to_lowercase();
        let tid = tr.get("id")?.as_str()?;
        if site == "youtube" {
            Some(format!("https://www.youtube.com/watch?v={tid}"))
        } else {
            None
        }
    });

    let studios = media
        .get("studios")
        .and_then(|s| s.get("nodes"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|n| n.get("name").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let duration = media
        .get("duration")
        .and_then(Value::as_i64)
        .map(|d| format!("{d} min per ep"));

    Some(AnimeDetails {
        id: summary.id,
        title: summary.title,
        romaji_title: summary.romaji_title,
        english_title: title_obj.get("english").and_then(Value::as_str).map(str::to_string),
        synonyms: summary.synonyms,
        poster_url,
        banner_image: summary.banner_image,
        format: summary.format,
        status: summary.status,
        score: summary.score,
        premiered: summary.premiered,
        duration,
        episode_count: summary.episodes,
        latest_released_episode: summary.latest_released_episode,
        description: summary.description,
        trailer_url,
        studios,
    })
}

async fn post_graphql(client: &reqwest::Client, query: &str, variables: Value) -> Result<Value, String> {
    let resp = client
        .post(ANILIST_URL)
        .json(&json!({ "query": query, "variables": variables }))
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("AniList HTTP {}", resp.status()));
    }
    let payload: Value = resp.json().await.map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Some(errs) = payload.get("errors") {
        return Err(format!("AniList GraphQL error: {errs}"));
    }
    Ok(payload.get("data").cloned().unwrap_or(Value::Null))
}

pub fn get_cached_latest() -> Option<Vec<AnimeSummary>> {
    get_cached_json::<Vec<AnimeSummary>>("latest", None).map(|(d, _)| d)
}

pub async fn fetch_latest_episodes(client: &reqwest::Client, force: bool) -> Result<Vec<AnimeSummary>, String> {
    if !force {
        if let Some((cached, true)) = get_cached_json::<Vec<AnimeSummary>>("latest", Some(HOME_TTL_SECS)) {
            return Ok(cached);
        }
    }

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let query = format!(
        "query ($now: Int, $page: Int) {{ Page(page: $page, perPage: 50) {{ pageInfo {{ hasNextPage }} airingSchedules(airingAt_lesser: $now, sort: TIME_DESC) {{ id episode airingAt media {{ {MEDIA_FIELDS} }} }} }} }}"
    );

    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for page in 1..=2 {
        let data = post_graphql(client, &query, json!({ "now": now_ts, "page": page })).await?;
        let page_obj = data.get("Page").unwrap_or(&Value::Null);
        let schedules = page_obj
            .get("airingSchedules")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for sched in schedules {
            let media = sched.get("media").unwrap_or(&Value::Null);
            let ep = sched.get("episode").and_then(Value::as_i64);
            let airing_at = sched.get("airingAt").and_then(Value::as_i64);
            if let Some(item) = map_summary(media, ep, airing_at) {
                if seen.insert(item.id) {
                    out.push(item);
                }
            }
        }

        let has_next = page_obj
            .get("pageInfo")
            .and_then(|p| p.get("hasNextPage"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !has_next {
            break;
        }
    }

    set_cached_json("latest", &out);
    Ok(out)
}

pub fn get_cached_calendar(date_key: &str) -> Option<Vec<AnimeSummary>> {
    get_cached_json::<Vec<AnimeSummary>>(&format!("calendar_{date_key}"), None).map(|(d, _)| d)
}

pub async fn fetch_weekly_calendar(
    client: &reqwest::Client,
    week_start: i64,
    week_end: i64,
    date_key: &str,
    force: bool,
) -> Result<Vec<AnimeSummary>, String> {
    let cache_key = format!("calendar_{date_key}");
    if !force {
        if let Some((cached, true)) = get_cached_json::<Vec<AnimeSummary>>(&cache_key, Some(CALENDAR_TTL_SECS)) {
            return Ok(cached);
        }
    }

    let query = format!(
        "query ($weekStart: Int, $weekEnd: Int, $page: Int) {{ Page(page: $page, perPage: 50) {{ pageInfo {{ hasNextPage }} airingSchedules(airingAt_greater: $weekStart, airingAt_lesser: $weekEnd, sort: TIME) {{ id episode airingAt media {{ {MEDIA_FIELDS} }} }} }} }}"
    );

    let mut out = Vec::new();
    for page in 1..=5 {
        let data = post_graphql(
            client,
            &query,
            json!({ "weekStart": week_start, "weekEnd": week_end, "page": page }),
        )
        .await?;
        let page_obj = data.get("Page").unwrap_or(&Value::Null);
        let schedules = page_obj
            .get("airingSchedules")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        for sched in schedules {
            let media = sched.get("media").unwrap_or(&Value::Null);
            let ep = sched.get("episode").and_then(Value::as_i64);
            let airing_at = sched.get("airingAt").and_then(Value::as_i64);
            if let Some(item) = map_summary(media, ep, airing_at) {
                out.push(item);
            }
        }

        let has_next = page_obj
            .get("pageInfo")
            .and_then(|p| p.get("hasNextPage"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !has_next {
            break;
        }
    }

    set_cached_json(&cache_key, &out);
    Ok(out)
}

pub async fn search_anime(client: &reqwest::Client, raw_query: &str) -> Result<Vec<AnimeSummary>, String> {
    let cleaned: String = raw_query
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() || c == '-' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let normalized = if cleaned.is_empty() { raw_query.trim().to_string() } else { cleaned };
    if normalized.is_empty() {
        return Ok(Vec::new());
    }

    let query = format!(
        "query ($search: String) {{ Page(page: 1, perPage: 30) {{ media(search: $search, type: ANIME, sort: [SEARCH_MATCH, POPULARITY_DESC], isAdult: false) {{ {MEDIA_FIELDS} }} }} }}"
    );

    let data = post_graphql(client, &query, json!({ "search": normalized })).await?;
    let media = data
        .get("Page")
        .and_then(|p| p.get("media"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    Ok(media.iter().filter_map(|m| map_summary(m, None, None)).collect())
}

pub async fn fetch_anime_details(client: &reqwest::Client, id: i64) -> Result<AnimeDetails, String> {
    let cache_key = format!("details_v2_{id}");
    if let Some((cached, true)) = get_cached_json::<AnimeDetails>(&cache_key, Some(DETAILS_TTL_SECS)) {
        return Ok(cached);
    }

    let query = format!("query ($id: Int) {{ Media(id: $id, type: ANIME) {{ {MEDIA_FIELDS} }} }}");
    let data = post_graphql(client, &query, json!({ "id": id })).await?;
    let media = data.get("Media").ok_or_else(|| format!("No media found for id {id}"))?;
    let details = map_details(media).ok_or_else(|| "Failed to map AniList Media".to_string())?;
    set_cached_json(&cache_key, &details);
    Ok(details)
}
