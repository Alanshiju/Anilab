use crate::models::StreamResult;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn reject_com(path: PathBuf) -> Option<PathBuf> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("com"))
        .unwrap_or(false)
    {
        let sibling = path.with_extension("exe");
        if sibling.is_file() {
            return Some(sibling);
        }
        return None;
    }
    if path.is_file() { Some(path) } else { None }
}

pub fn find_mpv_executable(override_path: Option<&str>) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["player/mpv.exe", "mpv.exe"] {
                let cand = dir.join(rel);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }

    if let Some(ov) = override_path.filter(|s| !s.trim().is_empty()) {
        if let Some(valid) = reject_com(PathBuf::from(ov)) {
            return Some(valid);
        }
    }

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let scoop_cand = PathBuf::from(profile)
            .join("scoop")
            .join("apps")
            .join("mpv")
            .join("current")
            .join("mpv.exe");
        if scoop_cand.is_file() {
            return Some(scoop_cand);
        }
    }

    if let Ok(path_env) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_env) {
            for name in ["mpv.exe", "mpv"] {
                let cand = dir.join(name);
                if let Some(valid) = reject_com(cand) {
                    return Some(valid);
                }
            }
        }
    }

    None
}

pub fn launch_mpv(
    mpv_exe: &Path,
    stream: &StreamResult,
    start_seconds: Option<f64>,
    track_lua: Option<&Path>,
) -> Result<(Child, Option<PathBuf>), String> {
    let mut cmd = Command::new(mpv_exe);
    cmd.args([
        "--no-ytdl",
        "--force-window=immediate",
        "--hls-bitrate=3200000",
        "--cache=yes",
        "--cache-secs=90",
        "--demuxer-max-bytes=120M",
    ]);

    if let Some(start) = start_seconds {
        if start > 5.0 {
            cmd.arg(format!("--start={start:.1}"));
        }
    }

    let mut progress_out: Option<PathBuf> = None;
    if let Some(lua) = track_lua.filter(|p| p.is_file()) {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let out_path = std::env::temp_dir().join(format!(
            "anilab_mpv_{}_{}.json",
            std::process::id(),
            ts
        ));
        cmd.arg(format!("--script={}", lua.display()));
        cmd.arg(format!("--script-opts=anilab-out={}", out_path.display()));
        progress_out = Some(out_path);
    }

    let mut header_fields = Vec::new();
    for (k, v) in &stream.headers {
        let low = k.to_ascii_lowercase();
        if (low == "referer" || low == "referrer" || low == "user-agent") && !v.trim().is_empty() {
            header_fields.push(format!("{k}: {v}"));
        }
    }
    if !header_fields.is_empty() {
        cmd.arg(format!("--http-header-fields={}", header_fields.join(",")));
    }

    if let Some(aud) = &stream.audio_url {
        if !aud.trim().is_empty() {
            cmd.arg(format!("--audio-file={aud}"));
        }
    }
    for aud in &stream.audio_urls {
        if !aud.trim().is_empty() && stream.audio_url.as_deref() != Some(aud.as_str()) {
            cmd.arg(format!("--audio-file={aud}"));
        }
    }
    if let Some(sub) = stream.subtitles.first() {
        if !sub.url.trim().is_empty() {
            cmd.arg(format!("--sub-file={}", sub.url));
        }
    }

    cmd.arg(&stream.url);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch MPV ({}): {e}", mpv_exe.display()))?;
    Ok((child, progress_out))
}
