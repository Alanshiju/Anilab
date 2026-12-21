# AniLab Desktop

A fast, native **Rust + Tauri v2 + React + TypeScript + Tailwind CSS** desktop anime catalog and pluggable **MPV** playback shell. Built for sub-second native startup, featuring an Apple-inspired frosted-glass UI with Windows 11 Mica vibrancy, **AniList GraphQL** feeds (`Latest Episodes`, `Weekly Release Calendar`, `Search`), smart **Continue Watching** with exact MPV timestamp resume & ending-credit auto-advance, **Wishlist**, **Watch Latest**, persistent disk caching, and per-title `Fix Match` overrides.

---

## Highlights & v2.3 Features
* **Native Tauri v2 + Rust Backend (`anilab_tauri/src-tauri/`):**
  * **`anilist.rs` & `storage.rs`**: Queries AniList GraphQL (`https://graphql.anilist.co`) for true chronological `Latest Episodes` (`airingSchedules`, deduplicated and non-adult), a full 7-day `Weekly Release Calendar` (cached by local date `YYYY-MM-DD`), `Search` (`[SEARCH_MATCH, POPULARITY_DESC]` with English, Romaji, and synonyms), and `latestReleasedEpisode` from `nextAiringEpisode`. Persists JSON caches under `%LOCALAPPDATA%\AniLabTauri\cache\` for instant stale-while-revalidate startup.
  * **Hardened MPV Playback, Content-Based Subtitles & Split-Audio (`player.rs`)**: Silently locates and launches `mpv.exe` (`CREATE_NO_WINDOW`) with `--hwdec=auto-safe`, `--network-timeout=20`, HLS transient HTTP retry (`--demuxer-lavf-o=reconnect_on_http_error=4xx,5xx,reconnect_delay_max=5`), `--hls-bitrate=3200000`, generous demuxer caching (`--cache=yes --cache-secs=90 --demuxer-max-bytes=120M`), and HTTP header forwarding (`Referer`, `User-Agent`) ordered before `--audio-file`, `--sub-file`, and the stream URL. Pre-downloads external subtitle tracks (15s timeout + 1 retry), detects `.vtt` / `.ass` / `.srt` format from file content (handling disguised URLs like `.jpeg`/`.png`), strips problematic WebVTT `STYLE` blocks, forces `--sub-visibility=yes` and `--sid=1`, guards against empty stream URLs, and cleans up temp files on exit.
  * **Smart Continue Watching & Auto-Advance (`track_progress.lua` & `lib.rs`)**: Tracks every watched anime immediately on launch (even 1–2s sessions), writes progress on `file-loaded`, every 2s, and on `end-file`/`shutdown`, and automatically advances **Continue Watching** to `Ep N+1` at `00:00` when stopping in the last 3 minutes / ending credits (`duration - position <= 180s` or `>= 88%`).
  * **Latest Released Episode & 1-Click Watch Latest**: Details pages display a `Released: Ep X / Y` badge alongside a prominent **Watch Latest (Ep X)** button next to **Play Next**.
  * **Wishlist Persistence (`wishlist.json`)**: Save and remove anime with the frosted-glass bookmark/heart toggle on every card or in the Details view, displayed in the dedicated **Wishlist** tab.
  * **Space-Safe Windows Paths & Pluggable Resolver (`resolver.rs`)**: Quote-aware command argument parsing and Windows 8.3 short-path/fallback temp handling prevent failures on usernames or install paths with spaces. Sanitizes search strings, generates ordinal-swapped & Romaji/synonym candidates, and invokes a user-configured `resolverCommand` (or the bundled `resources/resolver.py` stub) with optional per-ID `Fix Match` overrides (`match_overrides.json`).
  * **Real Python 3 Detection & One-Click Winget Setup**: Verifies real Python 3 interpreters (ignoring Windows Store `WindowsApps` aliases) alongside `mpv.exe` and a reachable resolver command on startup, offering one-click **Install MPV (Winget)** and **Install Python (Winget)** buttons in the conditional warning banner.
* **React + TypeScript + Tailwind CSS Frontend (`anilab_tauri/src/`):**
  * Windows 11 Mica vibrancy (`window-vibrancy`) + CSS `backdrop-filter: blur(20px)` glass panels and ambient mesh gradients.
  * 5-tab top glass navigation (**Latest Episodes** | **Continue Watching** | **Wishlist** | **Calendar** | **Search**) with responsive CSS Grids and direct-resume progress cards (`mm:ss / mm:ss` badge, progress bar, `Info`, and `Remove` actions).
  * Details view with blurred poster hero banner, **Play Next**, **Watch Latest**, **Episodes** picker, **Fix Match / Override Title** (`query` + `Result Index`), **Wishlist** toggle, and **Watch Trailer**.

---

## Project Layout

```text
anilab_tauri/
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── src/
│   ├── App.tsx                       # 5-tab glass nav, grids, Continue Watching, Wishlist, Env Banner
│   ├── types.ts
│   └── components/
│       ├── AnimeCard.tsx             # Frosted glass card with lazy poster, wishlist toggle & time badge
│       ├── DetailsView.tsx           # Hero banner, Play Next, Watch Latest, Episodes & Fix Match modals
│       └── SettingsModal.tsx         # MPV path & quote-safe resolver command configuration
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json               # Bundle config (MSI + NSIS, resources, icon)
    ├── icons/anilab.ico
    ├── resources/
    │   ├── resolver.py               # Public-safe example resolver stub (streams.json lookup)
    │   └── track_progress.lua        # MPV playback position tracker for Continue Watching
    └── src/
        ├── anilist.rs                # AniList GraphQL client + disk cache
        ├── lib.rs                    # Tauri commands, events, Winget helpers & Mica vibrancy setup
        ├── models.rs                 # Serde models
        ├── player.rs                 # Silent MPV discovery, subtitle pre-download & hardened launcher
        ├── resolver.rs               # Python detection, quote-aware/space-safe resolver runner
        └── storage.rs                # Config, watch state, wishlist, continue watching, overrides & cache
```

---

## Development & Building Installers

1. **Install frontend dependencies:**
   ```powershell
   cd anilab_tauri
   npm install
   ```

2. **Run in development mode:**
   ```powershell
   cd anilab_tauri
   npm run tauri dev
   ```

3. **Build Windows installers (`.msi` and NSIS `-setup.exe`):**
   ```powershell
   cd anilab_tauri
   npm run tauri build
   ```
   Installers are output to `anilab_tauri/src-tauri/target/release/bundle/msi/` and `anilab_tauri/src-tauri/target/release/bundle/nsis/`.

---

## Disclaimer
This software does **not** host, bundle, scrape, or provide any media streams or copyrighted content. Catalog metadata is fetched from the public **AniList GraphQL API** (`graphql.anilist.co`), and episode playback is intended strictly for user-supplied, authorized media sources and local files.
