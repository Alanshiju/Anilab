mod anilist;
mod models;
mod player;
mod resolver;
mod storage;

use models::{
    AnimeDetails, AnimeSummary, AppConfig, ContinueWatchingItem, EnvironmentStatus, MatchOverride,
};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::{Emitter, Manager};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

pub struct AppState {
    pub http: reqwest::Client,
}

#[tauri::command]
fn get_cached_latest() -> Option<Vec<AnimeSummary>> {
    anilist::get_cached_latest()
}

#[tauri::command]
async fn get_latest_episodes(
    state: tauri::State<'_, AppState>,
    force: Option<bool>,
) -> Result<Vec<AnimeSummary>, String> {
    anilist::fetch_latest_episodes(&state.http, force.unwrap_or(false)).await
}

#[tauri::command]
fn get_cached_calendar(date_key: String) -> Option<Vec<AnimeSummary>> {
    anilist::get_cached_calendar(&date_key)
}

#[tauri::command]
async fn get_weekly_calendar(
    state: tauri::State<'_, AppState>,
    week_start: i64,
    week_end: i64,
    date_key: String,
    force: Option<bool>,
) -> Result<Vec<AnimeSummary>, String> {
    anilist::fetch_weekly_calendar(&state.http, week_start, week_end, &date_key, force.unwrap_or(false)).await
}

#[tauri::command]
async fn search_anime(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<Vec<AnimeSummary>, String> {
    anilist::search_anime(&state.http, &query).await
}

#[tauri::command]
async fn get_anime_details(
    state: tauri::State<'_, AppState>,
    id: i64,
) -> Result<AnimeDetails, String> {
    anilist::fetch_anime_details(&state.http, id).await
}

fn command_exists(bin: &str) -> bool {
    let p = Path::new(bin);
    if p.is_file() {
        return true;
    }
    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            for ext in ["", ".exe", ".cmd", ".bat"] {
                let cand = dir.join(format!("{bin}{ext}"));
                if cand.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

fn resolve_bundled_resource(app: &tauri::AppHandle, rel: &str) -> Option<PathBuf> {
    if let Ok(p) = app.path().resolve(rel, BaseDirectory::Resource) {
        if p.is_file() {
            return Some(p);
        }
    }
    let dev_cand = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    if dev_cand.is_file() {
        return Some(dev_cand);
    }
    None
}

#[tauri::command]
fn check_environment(app: tauri::AppHandle) -> EnvironmentStatus {
    let cfg = storage::load_config();
    let mpv = player::find_mpv_executable(cfg.mpv_path.as_deref());
    let python_found = resolver::find_python_command().is_some();
    let resolver_configured = !cfg.resolver_command.is_empty();
    let custom_reachable = if let Some(first) = cfg.resolver_command.first() {
        if !command_exists(first) {
            false
        } else if cfg.resolver_command.len() > 1 {
            let script = Path::new(&cfg.resolver_command[1]);
            !cfg.resolver_command[1].ends_with(".py") || script.is_file()
        } else {
            true
        }
    } else {
        false
    };
    let bundled_reachable =
        python_found && resolve_bundled_resource(&app, "resources/resolver.py").is_some();
    EnvironmentStatus {
        mpv_found: mpv.is_some(),
        mpv_path: mpv.map(|p| p.display().to_string()),
        python_found,
        resolver_configured,
        resolver_reachable: custom_reachable || bundled_reachable,
    }
}

#[tauri::command]
fn install_mpv() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NEW_CONSOLE: u32 = 0x00000010;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoExit",
            "-Command",
            "winget install -e --id shinchiro.mpv --accept-package-agreements --accept-source-agreements",
        ]);
        cmd.creation_flags(CREATE_NEW_CONSOLE);
        cmd.spawn()
            .map(|_| "Launched winget MPV installer in PowerShell.".to_string())
            .map_err(|e| format!("Failed to launch PowerShell winget installer: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Winget installer is only supported on Windows.".to_string())
    }
}

#[tauri::command]
fn install_python() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        const CREATE_NEW_CONSOLE: u32 = 0x00000010;
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoExit",
            "-Command",
            "winget install -e --id Python.Python.3.13 --accept-package-agreements --accept-source-agreements",
        ]);
        cmd.creation_flags(CREATE_NEW_CONSOLE);
        cmd.spawn()
            .map(|_| "Launched winget Python 3.13 installer in PowerShell.".to_string())
            .map_err(|e| format!("Failed to launch PowerShell winget installer: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("Winget installer is only supported on Windows.".to_string())
    }
}

#[tauri::command]
fn get_config() -> AppConfig {
    storage::load_config()
}

#[tauri::command]
fn save_config(config: AppConfig) -> Result<(), String> {
    storage::save_config(&config)
}

#[tauri::command]
fn get_last_watched(anime_id: i64) -> Option<String> {
    storage::load_watch_state()
        .last_watched
        .get(&anime_id.to_string())
        .cloned()
}

#[tauri::command]
fn get_match_override(anime_id: i64) -> Option<MatchOverride> {
    storage::load_match_overrides().get(&anime_id).cloned()
}

#[tauri::command]
fn save_match_override(anime_id: i64, override_entry: MatchOverride) -> Result<(), String> {
    storage::save_match_override(anime_id, override_entry)
}

#[tauri::command]
fn get_wishlist() -> Vec<AnimeSummary> {
    storage::load_wishlist()
}

#[tauri::command]
fn toggle_wishlist(anime: AnimeSummary) -> Result<Vec<AnimeSummary>, String> {
    storage::toggle_wishlist(anime)
}

#[tauri::command]
fn get_continue_watching() -> Vec<ContinueWatchingItem> {
    storage::load_continue_watching()
}

#[tauri::command]
fn remove_continue_watching(anime_id: i64) -> Result<Vec<ContinueWatchingItem>, String> {
    storage::remove_continue_watching(anime_id)
}

#[derive(Deserialize)]
struct MpvProgressPayload {
    position: f64,
    duration: f64,
}

#[tauri::command]
async fn play_episode(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    anime_id: i64,
    title: String,
    alt_title: Option<String>,
    synonyms: Vec<String>,
    episode: String,
    anime: Option<AnimeSummary>,
    start_seconds: Option<f64>,
) -> Result<String, String> {
    let bundled_resolver = resolve_bundled_resource(&app, "resources/resolver.py");
    let track_lua = resolve_bundled_resource(&app, "resources/track_progress.lua");
    let ep_clone = episode.clone();
    let title_clone = title.clone();
    let alt_clone = alt_title.clone();
    let syn_clone = synonyms.clone();

    let (stream, mpv_exe) = tokio::task::spawn_blocking(move || {
        let cfg = storage::load_config();
        let overrides = storage::load_match_overrides();
        let ov = overrides.get(&anime_id);
        let stream = resolver::resolve_stream(
            &cfg,
            bundled_resolver.as_deref(),
            ov,
            &title_clone,
            alt_clone.as_deref(),
            &syn_clone,
            &ep_clone,
        )?;
        let mpv_exe = player::find_mpv_executable(cfg.mpv_path.as_deref())
            .ok_or_else(|| "mpv.exe not found. Set mpvPath in Settings or install mpv.".to_string())?;
        Ok::<_, String>((stream, mpv_exe))
    })
    .await
    .map_err(|e| format!("Playback task failed: {e}"))??;

    let (sub_targets, sub_temp_files) = player::prepare_subtitles(&state.http, &stream).await;
    let mpv_display = mpv_exe.display().to_string();
    let (mut child, progress_path) = player::launch_mpv(
        &mpv_exe,
        &stream,
        start_seconds,
        track_lua.as_deref(),
        &sub_targets,
    )?;
    let _ = storage::set_last_watched(anime_id, &episode);

    let summary = anime.unwrap_or(AnimeSummary {
        id: anime_id,
        title,
        romaji_title: alt_title,
        synonyms,
        poster_url: None,
        banner_image: None,
        format: None,
        score: None,
        latest_episode: Some(episode.clone()),
        airing_at: None,
        premiered: None,
        status: None,
        episodes: None,
        latest_released_episode: None,
        description: None,
    });

    // Immediately record the anime in Continue Watching so even a 1-second session is kept.
    let initial_pos = start_seconds.unwrap_or(0.0).max(0.0);
    let existing_dur = storage::load_continue_watching()
        .into_iter()
        .find(|it| it.anime.id == anime_id && it.episode == episode)
        .map(|it| it.duration)
        .unwrap_or(0.0);
    let _ = storage::upsert_continue_watching(summary.clone(), &episode, initial_pos, existing_dur);
    let _ = app.emit("continue-watching-updated", ());

    let ep_msg = episode.clone();
    let app_handle = app.clone();
    let launched_at = std::time::Instant::now();
    tokio::spawn(async move {
        let _ = tokio::task::spawn_blocking(move || {
            let _ = child.wait();
            let elapsed_secs = launched_at.elapsed().as_secs_f64();

            let mut saved_pos = initial_pos;
            let mut saved_dur = existing_dur;
            let mut got_file_progress = false;

            if let Some(path) = progress_path {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    if let Ok(p) = serde_json::from_str::<MpvProgressPayload>(&raw) {
                        saved_pos = p.position.max(0.0);
                        if p.duration > 0.0 {
                            saved_dur = p.duration;
                        }
                        got_file_progress = true;
                    }
                }
                let _ = std::fs::remove_file(&path);
            }
            for sub_path in sub_temp_files {
                let _ = std::fs::remove_file(&sub_path);
            }

            if !got_file_progress || saved_pos <= 0.0 {
                if elapsed_secs >= 0.5 {
                    saved_pos = initial_pos + elapsed_secs;
                }
            }

            let reached_ending = saved_dur > 0.0
                && ((saved_dur - saved_pos) <= 180.0 || (saved_pos / saved_dur) >= 0.88);

            if reached_ending {
                let _ = storage::set_last_watched(anime_id, &episode);
                let cur_ep_num = episode.trim().parse::<u32>().ok();
                let is_series_finished = summary.status.as_deref() == Some("FINISHED")
                    && summary.episodes.is_some()
                    && cur_ep_num
                        .map(|n| n as i32 >= summary.episodes.unwrap())
                        .unwrap_or(false);

                if is_series_finished {
                    let _ = storage::upsert_continue_watching(
                        summary,
                        &episode,
                        saved_dur,
                        saved_dur,
                    );
                } else if let Some(n) = cur_ep_num {
                    let next_ep = (n + 1).to_string();
                    let _ = storage::upsert_continue_watching(summary, &next_ep, 0.0, 0.0);
                } else {
                    let _ = storage::upsert_continue_watching(summary, &episode, 0.0, saved_dur);
                }
            } else {
                let _ = storage::upsert_continue_watching(summary, &episode, saved_pos, saved_dur);
            }
        })
        .await;
        let _ = app_handle.emit("continue-watching-updated", ());
    });

    Ok(format!("Playing Ep {ep_msg} in MPV ({mpv_display})"))
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if url.trim().is_empty() {
        return Err("Empty URL".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", &url]);
        cmd.creation_flags(0x08000000);
        cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("reqwest client");

    tauri::Builder::default()
        .manage(AppState { http })
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    let _ = window_vibrancy::apply_mica(&window, Some(true));
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_cached_latest,
            get_latest_episodes,
            get_cached_calendar,
            get_weekly_calendar,
            search_anime,
            get_anime_details,
            check_environment,
            install_mpv,
            install_python,
            get_config,
            save_config,
            get_last_watched,
            get_match_override,
            save_match_override,
            get_wishlist,
            toggle_wishlist,
            get_continue_watching,
            remove_continue_watching,
            play_episode,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
