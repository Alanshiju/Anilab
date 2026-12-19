use crate::models::{AppConfig, MatchOverride, StreamResult};
use crate::storage::app_data_dir;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Quote-aware command splitter that preserves Windows backslashes.
#[allow(dead_code)]
pub fn parse_command_args(raw: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut in_token = false;

    for ch in raw.chars() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => {
                cur.push(ch);
            }
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                in_token = true;
            }
            None if ch.is_whitespace() => {
                if in_token {
                    args.push(std::mem::take(&mut cur));
                    in_token = false;
                }
            }
            None => {
                cur.push(ch);
                in_token = true;
            }
        }
    }
    if in_token {
        args.push(cur);
    }
    args
}

/// Strip brackets/punctuation (`[ ] ( ) { } : ! ? ,`) and collapse whitespace.
pub fn sanitize_query(raw: &str) -> String {
    let stripped: String = raw
        .chars()
        .map(|c| {
            if "[](){}:!?,\"'".contains(c) {
                ' '
            } else {
                c
            }
        })
        .collect();
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn ordinal(n: u32) -> String {
    let suffix = if (10..=20).contains(&(n % 100)) {
        "th"
    } else {
        match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        }
    };
    format!("{n}{suffix}")
}

/// Convert `Season 2` <-> `2nd Season` (and 3rd, 4th, etc.).
pub fn swap_season_ordinals(text: &str) -> Option<String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let mut out = Vec::with_capacity(tokens.len());
    let mut changed = false;
    let mut i = 0;
    while i < tokens.len() {
        if i + 1 < tokens.len() && tokens[i].eq_ignore_ascii_case("season") {
            if let Ok(n) = tokens[i + 1].parse::<u32>() {
                out.push(format!("{} Season", ordinal(n)));
                changed = true;
                i += 2;
                continue;
            }
        }
        if i + 1 < tokens.len() && tokens[i + 1].eq_ignore_ascii_case("season") {
            let lower = tokens[i].to_ascii_lowercase();
            for suf in ["st", "nd", "rd", "th"] {
                if let Some(num_str) = lower.strip_suffix(suf) {
                    if let Ok(n) = num_str.parse::<u32>() {
                        out.push(format!("Season {n}"));
                        changed = true;
                        i += 2;
                        break;
                    }
                }
            }
            if changed && out.last().map(|s| s.starts_with("Season ")).unwrap_or(false) {
                i += 2;
                continue;
            }
        }
        out.push(tokens[i].to_string());
        i += 1;
    }
    if changed { Some(out.join(" ")) } else { None }
}

pub fn build_candidates(
    title: &str,
    alt_title: Option<&str>,
    synonyms: &[String],
    override_entry: Option<&MatchOverride>,
) -> Vec<String> {
    let mut raw = Vec::new();
    if let Some(ov) = override_entry {
        if let Some(q_raw) = ov.query.as_deref() {
            let q = sanitize_query(q_raw);
            if !q.is_empty() {
                raw.push(q);
            }
        }
    }
    for t in std::iter::once(title)
        .chain(alt_title.into_iter())
        .chain(synonyms.iter().map(String::as_str))
    {
        let clean = sanitize_query(t);
        if !clean.is_empty() {
            if let Some(swapped) = swap_season_ordinals(&clean) {
                raw.push(clean);
                raw.push(swapped);
            } else {
                raw.push(clean);
            }
        }
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for cand in raw {
        let key = cand.to_ascii_lowercase();
        if seen.insert(key) {
            out.push(cand);
        }
    }
    out
}

fn is_windows_store_stub(path: &Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .contains("\\microsoft\\windowsapps\\")
}

fn verify_python_candidate(bin: &str, prefix_args: &[&str]) -> bool {
    let mut cmd = Command::new(bin);
    cmd.args(prefix_args).arg("--version");
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let Ok(out) = cmd.output() else {
        return false;
    };
    if !out.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = format!("{stdout} {stderr}");
    combined.trim().starts_with("Python 3.")
}

/// Locate a real Python 3 interpreter (ignoring Windows Store aliases).
pub fn find_python_command() -> Option<Vec<String>> {
    let mut candidates: Vec<(String, Vec<&'static str>)> = Vec::new();

    #[cfg(target_os = "windows")]
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let py_root = PathBuf::from(local).join("Programs").join("Python");
        if let Ok(entries) = std::fs::read_dir(py_root) {
            let mut dirs: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|n| n.starts_with("Python3"))
                            .unwrap_or(false)
                })
                .collect();
            dirs.sort();
            dirs.reverse();
            for d in dirs {
                let exe = d.join("python.exe");
                if exe.is_file() {
                    candidates.push((exe.display().to_string(), vec![]));
                }
            }
        }
    }

    if let Ok(path_env) = std::env::var("PATH") {
        for bin in ["python", "python3"] {
            for dir in std::env::split_paths(&path_env) {
                for ext in ["", ".exe"] {
                    let cand = dir.join(format!("{bin}{ext}"));
                    if cand.is_file() && !is_windows_store_stub(&cand) {
                        candidates.push((cand.display().to_string(), vec![]));
                    }
                }
            }
        }
    }

    candidates.push(("py".to_string(), vec!["-3"]));

    for (bin, args) in candidates {
        if verify_python_candidate(&bin, &args) {
            let mut out = vec![bin];
            out.extend(args.into_iter().map(str::to_string));
            return Some(out);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn win_short_path(path: &Path) -> Option<String> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    extern "system" {
        fn GetShortPathNameW(
            lpszLongPath: *const u16,
            lpszShortPath: *mut u16,
            cchBuffer: u32,
        ) -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let len = unsafe { GetShortPathNameW(wide.as_ptr(), std::ptr::null_mut(), 0) };
    if len == 0 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    let written = unsafe { GetShortPathNameW(wide.as_ptr(), buf.as_mut_ptr(), len) };
    if written == 0 || written >= len {
        return None;
    }
    let os = std::ffi::OsString::from_wide(&buf[..written as usize]);
    Some(os.to_string_lossy().into_owned())
}

fn space_safe_temp_dir() -> Option<String> {
    let cur = std::env::temp_dir();
    let cur_str = cur.to_string_lossy();
    if !cur_str.contains(' ') {
        return Some(cur_str.into_owned());
    }
    #[cfg(target_os = "windows")]
    if let Some(short) = win_short_path(&cur) {
        if !short.contains(' ') {
            return Some(short);
        }
    }
    let fallback = app_data_dir().join("tmp");
    let _ = std::fs::create_dir_all(&fallback);
    #[cfg(target_os = "windows")]
    if let Some(short) = win_short_path(&fallback) {
        if !short.contains(' ') {
            return Some(short);
        }
    }
    let sd = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
    let root_tmp = PathBuf::from(format!("{sd}\\Temp\\AniLabTauri"));
    let _ = std::fs::create_dir_all(&root_tmp);
    Some(root_tmp.display().to_string())
}

pub fn resolve_stream(
    config: &AppConfig,
    bundled_resolver: Option<&Path>,
    override_entry: Option<&MatchOverride>,
    title: &str,
    alt_title: Option<&str>,
    synonyms: &[String],
    episode: &str,
) -> Result<StreamResult, String> {
    let effective_cmd: Vec<String> = if !config.resolver_command.is_empty() {
        if config.resolver_command.len() == 1 && config.resolver_command[0].contains(' ') && !Path::new(&config.resolver_command[0]).is_file() {
            parse_command_args(&config.resolver_command[0])
        } else {
            config.resolver_command.clone()
        }
    } else if let (Some(script), Some(mut py_cmd)) = (
        bundled_resolver.filter(|p| p.is_file()),
        find_python_command(),
    ) {
        py_cmd.push(script.display().to_string());
        py_cmd
    } else {
        return Err(
            "No local resolver command is configured and bundled resources/resolver.py + Python 3 was not found.".to_string()
        );
    };

    let candidates = build_candidates(title, alt_title, synonyms, override_entry);
    let primary_title = candidates.first().cloned().unwrap_or_else(|| sanitize_query(title));
    let clean_alt = alt_title.map(sanitize_query).filter(|s| !s.is_empty());
    let clean_synonyms: Vec<String> = synonyms
        .iter()
        .map(|s| sanitize_query(s))
        .filter(|s| !s.is_empty() && s.is_ascii() && s.chars().any(|c| c.is_ascii_alphanumeric()))
        .collect();

    let exe = &effective_cmd[0];
    let mut cmd = Command::new(exe);
    for arg in &effective_cmd[1..] {
        cmd.arg(arg);
    }
    cmd.arg("--title").arg(&primary_title);
    if let Some(alt) = &clean_alt {
        if !alt.is_empty() {
            cmd.arg("--alt-title").arg(alt);
        }
    }
    let joined_synonyms = clean_synonyms.join(" | ");
    if !joined_synonyms.is_empty() {
        cmd.arg("--synonyms").arg(&joined_synonyms);
    }
    cmd.arg("--episode").arg(episode);
    if let Some(ov) = override_entry {
        if let Some(q_raw) = ov.query.as_deref() {
            let clean_ov = sanitize_query(q_raw);
            if !clean_ov.is_empty() {
                cmd.arg("--override-query").arg(clean_ov);
            }
        }
        if let Some(idx) = ov.index {
            cmd.arg("--index").arg(idx.to_string());
        }
    }

    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Some(safe_tmp) = space_safe_temp_dir() {
        cmd.env("TEMP", &safe_tmp);
        cmd.env("TMP", &safe_tmp);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to run resolver '{exe}': {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Resolver exited with status {}", output.status)
        } else {
            stderr
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let payload: Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("Invalid resolver JSON: {e}"))?;

    let stream_val = payload.get("stream").unwrap_or(&payload);
    if stream_val.is_null() {
        let err = payload
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("Resolver returned no stream for this episode.");
        return Err(err.to_string());
    }

    serde_json::from_value::<StreamResult>(stream_val.clone())
        .map_err(|e| format!("Invalid stream payload: {e}"))
}
