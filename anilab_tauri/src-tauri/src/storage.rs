use crate::models::{AnimeSummary, AppConfig, ContinueWatchingItem, MatchOverride, WatchState};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            if !local.trim().is_empty() {
                return PathBuf::from(local).join("AniLabTauri");
            }
        }
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        return PathBuf::from(home).join(".anilab_tauri");
    }
    PathBuf::from(".anilab_tauri")
}

pub fn cache_dir() -> PathBuf {
    app_data_dir().join("cache")
}

#[derive(Serialize, Deserialize)]
struct CacheEnvelope<T> {
    ts: u64,
    data: T,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn get_cached_json<T: DeserializeOwned>(key: &str, max_age_secs: Option<u64>) -> Option<(T, bool)> {
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' })
        .collect();
    let path = cache_dir().join(format!("{safe}.json"));
    let raw = fs::read_to_string(path).ok()?;
    let env: CacheEnvelope<T> = serde_json::from_str(&raw).ok()?;
    let is_fresh = match max_age_secs {
        Some(ttl) => now_secs().saturating_sub(env.ts) < ttl,
        None => true,
    };
    Some((env.data, is_fresh))
}

pub fn set_cached_json<T: Serialize>(key: &str, data: &T) {
    let dir = cache_dir();
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let safe: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' })
        .collect();
    let path = dir.join(format!("{safe}.json"));
    let env = CacheEnvelope {
        ts: now_secs(),
        data,
    };
    if let Ok(json) = serde_json::to_string(&env) {
        let _ = fs::write(path, json);
    }
}

pub fn load_config() -> AppConfig {
    let path = app_data_dir().join("config.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &AppConfig) -> Result<(), String> {
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(dir.join("config.json"), json).map_err(|e| e.to_string())
}

pub fn load_watch_state() -> WatchState {
    let path = app_data_dir().join("state.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn set_last_watched(anime_id: i64, episode: &str) -> Result<(), String> {
    let mut state = load_watch_state();
    state.last_watched.insert(anime_id.to_string(), episode.to_string());
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    fs::write(dir.join("state.json"), json).map_err(|e| e.to_string())
}

pub fn load_match_overrides() -> HashMap<i64, MatchOverride> {
    let path = app_data_dir().join("match_overrides.json");
    let raw = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return HashMap::new(),
    };
    let map: HashMap<String, serde_json::Value> =
        serde_json::from_str(&raw).unwrap_or_default();
    let mut out = HashMap::new();
    for (k, v) in map {
        let Ok(id) = k.parse::<i64>() else { continue };
        match v {
            serde_json::Value::String(s) => {
                let trimmed = s.trim().to_string();
                if !trimmed.is_empty() {
                    out.insert(
                        id,
                        MatchOverride {
                            query: Some(trimmed),
                            index: None,
                        },
                    );
                }
            }
            other => {
                if let Ok(ov) = serde_json::from_value::<MatchOverride>(other) {
                    out.insert(id, ov);
                }
            }
        }
    }
    out
}

pub fn save_match_override(anime_id: i64, ov: MatchOverride) -> Result<(), String> {
    let mut map = load_match_overrides();
    let has_query = ov.query.as_deref().map(|s| !s.trim().is_empty()).unwrap_or(false);
    if !has_query && ov.index.is_none() {
        map.remove(&anime_id);
    } else {
        map.insert(anime_id, ov);
    }
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&map).map_err(|e| e.to_string())?;
    fs::write(dir.join("match_overrides.json"), json).map_err(|e| e.to_string())
}

pub fn load_wishlist() -> Vec<AnimeSummary> {
    let path = app_data_dir().join("wishlist.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn toggle_wishlist(anime: AnimeSummary) -> Result<Vec<AnimeSummary>, String> {
    let mut list = load_wishlist();
    if let Some(pos) = list.iter().position(|it| it.id == anime.id) {
        list.remove(pos);
    } else {
        list.insert(0, anime);
    }
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    fs::write(dir.join("wishlist.json"), json).map_err(|e| e.to_string())?;
    Ok(list)
}

pub fn load_continue_watching() -> Vec<ContinueWatchingItem> {
    let path = app_data_dir().join("continue_watching.json");
    let mut list: Vec<ContinueWatchingItem> = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    list
}

fn save_continue_watching(list: &[ContinueWatchingItem]) -> Result<(), String> {
    let dir = app_data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    fs::write(dir.join("continue_watching.json"), json).map_err(|e| e.to_string())
}

pub fn upsert_continue_watching(
    anime: AnimeSummary,
    episode: &str,
    position: f64,
    duration: f64,
) -> Result<Vec<ContinueWatchingItem>, String> {
    let mut list = load_continue_watching();
    list.retain(|it| it.anime.id != anime.id);
    list.insert(
        0,
        ContinueWatchingItem {
            anime,
            episode: episode.to_string(),
            position,
            duration,
            updated_at: now_secs(),
        },
    );
    save_continue_watching(&list)?;
    Ok(list)
}

pub fn remove_continue_watching(anime_id: i64) -> Result<Vec<ContinueWatchingItem>, String> {
    let mut list = load_continue_watching();
    list.retain(|it| it.anime.id != anime_id);
    save_continue_watching(&list)?;
    Ok(list)
}
