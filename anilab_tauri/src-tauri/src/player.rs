use crate::models::StreamResult;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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

/// Strip WebVTT `STYLE` blocks which can break FFmpeg's VTT parser in MPV.
pub fn strip_vtt_style_blocks(content: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut in_style = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if in_style {
            if trimmed.is_empty() {
                in_style = false;
            }
            continue;
        }
        if trimmed == "STYLE"
            || trimmed.starts_with("STYLE ")
            || trimmed.starts_with("STYLE\t")
        {
            in_style = true;
            continue;
        }
        out.push(line);
    }
    let mut joined = out.join("\n");
    if !joined.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

fn detect_subtitle_extension(url: &str, content: &str) -> &'static str {
    let trimmed = content.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("WEBVTT") {
        return "vtt";
    }
    if trimmed.contains("[Script Info]") {
        return "ass";
    }
    if trimmed.contains("-->") {
        return "srt";
    }
    let path_part = url.split('?').next().unwrap_or(url).to_ascii_lowercase();
    if path_part.ends_with(".srt") {
        "srt"
    } else if path_part.ends_with(".ass") {
        "ass"
    } else if path_part.ends_with(".ssa") {
        "ssa"
    } else {
        "vtt"
    }
}

fn prepare_subtitle_payload(url: &str, raw_text: &str) -> (&'static str, String) {
    let ext = detect_subtitle_extension(url, raw_text);
    if ext == "vtt" {
        let stripped_bom = raw_text.trim_start_matches('\u{feff}');
        (ext, strip_vtt_style_blocks(stripped_bom))
    } else {
        (ext, raw_text.to_string())
    }
}

/// Download external subtitle tracks to local temp files (with 15s timeout + 1 retry),
/// stripping WebVTT `STYLE` blocks. Falls back to the remote URL if downloading fails.
pub async fn prepare_subtitles(
    client: &reqwest::Client,
    stream: &StreamResult,
) -> (Vec<String>, Vec<PathBuf>) {
    let mut targets = Vec::new();
    let mut temp_files = Vec::new();
    if stream.subtitles.is_empty() {
        return (targets, temp_files);
    }

    let mut referer: Option<String> = None;
    let mut user_agent: Option<String> = None;
    for (k, v) in &stream.headers {
        let low = k.to_ascii_lowercase();
        let val = v.trim();
        if val.is_empty() {
            continue;
        }
        if low == "referer" || low == "referrer" {
            referer = Some(val.to_string());
        } else if low == "user-agent" {
            user_agent = Some(val.to_string());
        }
    }

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();

    for (idx, sub) in stream.subtitles.iter().enumerate() {
        let url = sub.url.trim();
        if url.is_empty() {
            continue;
        }

        let mut downloaded: Option<String> = None;
        for attempt in 0..2 {
            let mut req = client.get(url).timeout(Duration::from_secs(15));
            if let Some(ref r) = referer {
                req = req.header("Referer", r);
            }
            if let Some(ref ua) = user_agent {
                req = req.header("User-Agent", ua);
            }
            match req.send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(text) = resp.text().await {
                        if !text.trim().is_empty() {
                            downloaded = Some(text);
                            break;
                        }
                    }
                }
                _ => {
                    if attempt == 0 {
                        tokio::time::sleep(Duration::from_millis(350)).await;
                    }
                }
            }
        }

        if let Some(raw_text) = downloaded {
            let (ext, final_text) = prepare_subtitle_payload(url, &raw_text);
            let local_path = std::env::temp_dir()
                .join(format!("anilab_sub_{pid}_{ts}_{idx}.{ext}"));
            if std::fs::write(&local_path, final_text.as_bytes()).is_ok() {
                targets.push(local_path.display().to_string());
                temp_files.push(local_path);
                continue;
            }
        }

        // Fall back to remote URL only if local download/write failed.
        targets.push(url.to_string());
    }

    (targets, temp_files)
}

pub fn launch_mpv(
    mpv_exe: &Path,
    stream: &StreamResult,
    start_seconds: Option<f64>,
    track_lua: Option<&Path>,
    sub_targets: &[String],
) -> Result<(Child, Option<PathBuf>), String> {
    let stream_url = stream.url.trim();
    if stream_url.is_empty() {
        return Err("Resolver returned an empty stream URL".to_string());
    }

    let mut cmd = Command::new(mpv_exe);
    let sid_flag = if !sub_targets.is_empty() {
        "--sid=1"
    } else {
        "--sid=auto"
    };
    cmd.args([
        "--no-ytdl",
        "--force-window=immediate",
        "--hwdec=auto-safe",
        "--sub-visibility=yes",
        sid_flag,
        "--sub-auto=fuzzy",
        "--network-timeout=20",
        "--demuxer-lavf-o=reconnect_on_http_error=4xx,5xx,reconnect_delay_max=5",
        "--hls-bitrate=3200000",
        "--cache=yes",
        "--cache-secs=90",
        "--demuxer-max-bytes=120M",
    ]);

    if let Some(start) = start_seconds {
        if start > 0.5 {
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
    for sub_target in sub_targets {
        if !sub_target.trim().is_empty() {
            cmd.arg(format!("--sub-file={sub_target}"));
        }
    }

    cmd.arg(stream_url);

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch MPV ({}): {e}", mpv_exe.display()))?;
    Ok((child, progress_out))
}

#[cfg(test)]
mod tests {
    use super::{detect_subtitle_extension, launch_mpv, prepare_subtitle_payload, strip_vtt_style_blocks};
    use crate::models::StreamResult;
    use std::collections::HashMap;
    use std::path::Path;

    #[test]
    fn strips_vtt_style_blocks_and_preserves_cues() {
        let input = "WEBVTT\n\nSTYLE\n::cue { color: yellow; }\n\n00:00:01.000 --> 00:00:03.000\nHello world!\n";
        let out = strip_vtt_style_blocks(input);
        assert!(out.starts_with("WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nHello world!\n"));
        assert!(!out.contains("STYLE"));
        assert!(!out.contains("color: yellow"));
    }

    #[test]
    fn webvtt_from_jpeg_url_uses_vtt_extension_and_strips_style() {
        let raw = "\u{feff}WEBVTT\n\nSTYLE\n::cue { font-size: 14px; }\n\n00:00:02.000 --> 00:00:04.000\nCaption line\n";
        let (ext, cleaned) = prepare_subtitle_payload("https://cdn.example.com/subs/track.jpeg?tok=1", raw);
        assert_eq!(ext, "vtt");
        assert!(!cleaned.contains("STYLE"));
        assert!(cleaned.contains("Caption line"));
    }

    #[test]
    fn detects_ass_and_srt_from_content_and_rejects_empty_stream_url() {
        assert_eq!(
            detect_subtitle_extension("https://cdn.example.com/sub.png", "[Script Info]\nTitle: Test\n"),
            "ass"
        );
        assert_eq!(
            detect_subtitle_extension("https://cdn.example.com/sub.png", "1\n00:00:01,000 --> 00:00:02,000\nHi\n"),
            "srt"
        );

        let empty_stream = StreamResult {
            url: "   ".to_string(),
            headers: HashMap::new(),
            subtitles: vec![],
            audio_url: None,
            audio_urls: vec![],
            quality: None,
        };
        let err = launch_mpv(Path::new("mpv.exe"), &empty_stream, None, None, &[]).unwrap_err();
        assert_eq!(err, "Resolver returned an empty stream URL");
    }
}
