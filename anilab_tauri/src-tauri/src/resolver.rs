use crate::models::{AppConfig, MatchOverride, StreamResult};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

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

pub fn find_python_executable() -> Option<String> {
    for bin in ["python", "python3", "py"] {
        if let Ok(path_env) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_env) {
                for ext in ["", ".exe"] {
                    let cand = dir.join(format!("{bin}{ext}"));
                    if cand.is_file() {
                        return Some(cand.display().to_string());
                    }
                }
            }
        }
    }
    None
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
        config.resolver_command.clone()
    } else if let (Some(script), Some(py)) = (
        bundled_resolver.filter(|p| p.is_file()),
        find_python_executable(),
    ) {
        vec![py, script.display().to_string()]
    } else {
        return Err(
            "No local resolver command is configured and bundled resources/resolver.py + Python was not found.".to_string()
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
