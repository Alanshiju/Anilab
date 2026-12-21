use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimeSummary {
    pub id: i64,
    pub title: String,
    pub romaji_title: Option<String>,
    pub synonyms: Vec<String>,
    pub poster_url: Option<String>,
    pub banner_image: Option<String>,
    pub format: Option<String>,
    pub score: Option<String>,
    pub latest_episode: Option<String>,
    pub airing_at: Option<i64>,
    pub premiered: Option<String>,
    pub status: Option<String>,
    pub episodes: Option<i32>,
    #[serde(default)]
    pub latest_released_episode: Option<u32>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimeDetails {
    pub id: i64,
    pub title: String,
    pub romaji_title: Option<String>,
    pub english_title: Option<String>,
    pub synonyms: Vec<String>,
    pub poster_url: Option<String>,
    pub banner_image: Option<String>,
    pub format: Option<String>,
    pub status: Option<String>,
    pub score: Option<String>,
    pub premiered: Option<String>,
    pub duration: Option<String>,
    pub episode_count: Option<i32>,
    #[serde(default)]
    pub latest_released_episode: Option<u32>,
    pub description: Option<String>,
    pub trailer_url: Option<String>,
    pub studios: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub mpv_path: Option<String>,
    pub resolver_command: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentStatus {
    pub mpv_found: bool,
    pub mpv_path: Option<String>,
    pub python_found: bool,
    pub resolver_configured: bool,
    pub resolver_reachable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MatchOverride {
    #[serde(default, alias = "customQuery", alias = "custom_query")]
    pub query: Option<String>,
    #[serde(default, alias = "matchIndex", alias = "match_index")]
    pub index: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WatchState {
    pub last_watched: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinueWatchingItem {
    pub anime: AnimeSummary,
    pub episode: String,
    pub position: f64,
    pub duration: f64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleTrack {
    pub url: String,
    pub lang: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamResult {
    pub url: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub subtitles: Vec<SubtitleTrack>,
    pub audio_url: Option<String>,
    #[serde(default)]
    pub audio_urls: Vec<String>,
    pub quality: Option<String>,
}
