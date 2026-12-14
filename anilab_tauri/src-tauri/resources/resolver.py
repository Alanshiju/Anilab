#!/usr/bin/env python3
"""Example local stream resolver stub bundled with AniLab Desktop (Tauri).

To plug in your own authorized stream resolver, replace this script (or configure
`resolverCommand` in Settings / `%LOCALAPPDATA%\\AniLabTauri\\config.json`)
while preserving the JSON stdout contract:

  - When `--episode` is omitted:
      {"series_id": "...", "episodes": [{"id": "1", "number": "1", "title": "..."}]}
  - When `--episode` is provided:
      {"stream": {"url": "https://...", "headers": {}, "subtitles": [], "quality": "720p"}}
      or {"stream": null, "error": "..."}
  - Print ONLY valid JSON to stdout; write diagnostics to stderr.

By default, this stub looks up entries in `~/.anilab_desktop/streams.json` (or
`ANILAB_STREAMS_FILE`) and returns `{"stream": null}` when no matching entry exists.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
from pathlib import Path
from typing import Any


def normalize_title(title: str) -> str:
    return re.sub(r"[^a-z0-9]+", " ", title.lower()).strip()


def _load_local_streams(streams_path: Path | None = None) -> list[dict[str, Any]]:
    env_path = os.environ.get("ANILAB_STREAMS_FILE", "").strip()
    path = streams_path or (
        Path(env_path) if env_path else (Path.home() / ".anilab_desktop" / "streams.json")
    )
    if not path.is_file():
        return []
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except Exception:
        return []
    series = raw.get("series") if isinstance(raw, dict) else None
    return series if isinstance(series, list) else []


def _find_series_entry(
    candidates: list[str],
    *,
    index: int = 1,
    streams_path: Path | None = None,
) -> dict[str, Any] | None:
    targets = {normalize_title(t) for t in candidates if t and normalize_title(t)}
    if not targets:
        return None
    matches: list[dict[str, Any]] = []
    for entry in _load_local_streams(streams_path):
        if not isinstance(entry, dict):
            continue
        names = [entry.get("title"), *(entry.get("aliases") or [])]
        if any(isinstance(n, str) and normalize_title(n) in targets for n in names):
            matches.append(entry)
    if not matches:
        return None
    idx = max(0, min(len(matches) - 1, index - 1))
    return matches[idx]


def search_and_list_episodes(
    title: str,
    series_id: str | None,
    *,
    count: int = 24,
) -> dict[str, Any]:
    entry = _find_series_entry([title])
    if entry and isinstance(entry.get("episodes"), list) and entry["episodes"]:
        resolved_id = str(
            entry.get("id") or series_id or normalize_title(title).replace(" ", "-")
        )
        return {"series_id": resolved_id, "episodes": entry["episodes"]}

    resolved_id = series_id or (normalize_title(title).replace(" ", "-") or "series")
    episodes = [
        {
            "id": str(i),
            "number": str(i),
            "title": f"{title} - Episode {i}",
            "is_filler": False,
        }
        for i in range(1, max(1, count) + 1)
    ]
    return {"series_id": resolved_id, "episodes": episodes}


def resolve_episode_stream(
    title: str,
    series_id: str | None,
    episode: str,
    *,
    alt_title: str | None = None,
    synonyms: str | None = None,
    override_query: str | None = None,
    index: int = 1,
) -> dict[str, Any]:
    _ = series_id
    candidates: list[str] = []
    for val in (override_query, title, alt_title):
        if val and val.strip():
            candidates.append(val.strip())
    if synonyms:
        for syn in synonyms.split("|"):
            if syn.strip():
                candidates.append(syn.strip())

    entry = _find_series_entry(candidates, index=index)
    if entry:
        for ep in entry.get("episodes") or []:
            if not isinstance(ep, dict):
                continue
            if str(ep.get("id")) == str(episode) or str(ep.get("number")) == str(episode):
                stream = ep.get("stream")
                if isinstance(stream, dict) and stream.get("url"):
                    return {"stream": stream}

    return {
        "stream": None,
        "error": (
            f"No local stream configured for '{title}' Ep {episode}. "
            "Configure a custom resolver command in Settings or add entries to streams.json."
        ),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="AniLab Desktop resolver stub")
    parser.add_argument("--title", required=True, help="Primary anime title")
    parser.add_argument("--alt-title", default=None, help="Alternate/romaji title")
    parser.add_argument("--synonyms", default=None, help="Pipe-separated synonyms")
    parser.add_argument("--override-query", default=None, help="User override query")
    parser.add_argument("--index", type=int, default=1, help="1-based match index")
    parser.add_argument("--series-id", default=None, help="Optional series ID")
    parser.add_argument("--episode", default=None, help="Optional episode number/ID")
    parser.add_argument(
        "--count",
        type=int,
        default=int(os.environ.get("ANILAB_EPISODE_COUNT", "24")),
        help="Episode count when --episode is omitted",
    )
    args, _unknown = parser.parse_known_args()

    if args.episode:
        payload = resolve_episode_stream(
            args.title,
            args.series_id,
            args.episode,
            alt_title=args.alt_title,
            synonyms=args.synonyms,
            override_query=args.override_query,
            index=args.index,
        )
    else:
        payload = search_and_list_episodes(args.title, args.series_id, count=args.count)

    json.dump(payload, sys.stdout, ensure_ascii=False)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
