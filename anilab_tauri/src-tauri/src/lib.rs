mod anilist;
mod models;
mod player;
mod resolver;
mod storage;

use models::{AnimeDetails, AnimeSummary, AppConfig, EnvironmentStatus, MatchOverride};
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::path::BaseDirectory;
use tauri::Manager;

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

fn resolve_bundled_script(app: &tauri::AppHandle) -> Option<PathBuf> {
    if let Ok(p) = app.path().resolve("resources/resolver.py", BaseDirectory::Resource) {
        if p.is_file() {
            return Some(p);
        }
    }
    let dev_cand = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/resolver.py");
    if dev_cand.is_file() {
        return Some(dev_cand);
    }
    None
}

#[tauri::command]
fn check_environment(app: tauri::AppHandle) -> EnvironmentStatus {
    let cfg = storage::load_config();
    let mpv = player::find_mpv_executable(cfg.mpv_path.as_deref());
    let python_found = resolver::find_python_executable().is_some();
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
    let bundled_reachable = python_found && resolve_bundled_script(&app).is_some();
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
            "winget install -e --id Python.Python.3.12 --accept-package-agreements --accept-source-agreements",
        ]);
        cmd.creation_flags(CREATE_NEW_CONSOLE);
        cmd.spawn()
            .map(|_| "Launched winget Python 3.12 installer in PowerShell.".to_string())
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
async fn play_episode(
    app: tauri::AppHandle,
    anime_id: i64,
    title: String,
    alt_title: Option<String>,
    synonyms: Vec<String>,
    episode: String,
) -> Result<String, String> {
    let bundled = resolve_bundled_script(&app);
    tokio::task::spawn_blocking(move || {
        let cfg = storage::load_config();
        let overrides = storage::load_match_overrides();
        let ov = overrides.get(&anime_id);
        let stream = resolver::resolve_stream(
            &cfg,
            bundled.as_deref(),
            ov,
            &title,
            alt_title.as_deref(),
            &synonyms,
            &episode,
        )?;
        let mpv_exe = player::find_mpv_executable(cfg.mpv_path.as_deref())
            .ok_or_else(|| "mpv.exe not found. Set mpvPath in Settings or install mpv.".to_string())?;
        player::launch_mpv(&mpv_exe, &stream)?;
        let _ = storage::set_last_watched(anime_id, &episode);
        Ok(format!("Playing Ep {episode} in MPV ({})", mpv_exe.display()))
    })
    .await
    .map_err(|e| format!("Playback task failed: {e}"))?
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
            play_episode,
            open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
