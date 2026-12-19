# AniLab Desktop

A fast, native **Rust + Tauri v2 + React + TypeScript + Tailwind CSS** desktop anime catalog and pluggable **MPV** playback shell. Built for sub-second native startup, featuring an Apple-inspired frosted-glass UI with Windows 11 Mica vibrancy, **AniList GraphQL** feeds (`Latest Episodes`, `Weekly Release Calendar`, `Search`), **Continue Watching** with exact MPV timestamp resume, **Wishlist**, persistent disk caching, and per-title `Fix Match` overrides.

---

## Highlights & v2.1 Features
* **Native Tauri v2 + Rust Backend (`anilab_tauri/src-tauri/`):**
  * **`anilist.rs` & `storage.rs`**: Queries AniList GraphQL (`https://graphql.anilist.co`) for true chronological `Latest Episodes` (`airingSchedules`, deduplicated and non-adult), a full 7-day `Weekly Release Calendar` (cached by local date `YYYY-MM-DD`), and `Search` (`[SEARCH_MATCH, POPULARITY_DESC]` with English, Romaji, and synonyms). Persists JSON caches under `%LOCALAPPDATA%\AniLabTauri\cache\` for instant stale-while-revalidate startup.
  * **Continue Watching & MPV Timestamp Resume (`track_progress.lua` & `player.rs`)**: Silently locates and launches `mpv.exe` (`CREATE_NO_WINDOW`) with HLS bitrate capping (`--hls-bitrate=3200000`), generous demuxer caching (`--cache=yes --cache-secs=90 --demuxer-max-bytes=120M`), HTTP header forwarding (`Referer`, `User-Agent`), and external audio/subtitle tracks. A bundled Lua script tracks playback position every 5s and on exit, saving resume timestamps to `%LOCALAPPDATA%\AniLabTauri\continue_watching.json` (auto-marking episodes finished at ≥92%) and updating the UI in real time.
  * **Wishlist Persistence (`wishlist.json`)**: Save and remove anime with the frosted-glass bookmark/heart toggle on every card or in the Details view, displayed in the dedicated **Wishlist** tab.
  * **Space-Safe Windows Paths & Pluggable Resolver (`resolver.rs`)**: Quote-aware command argument parsing and Windows 8.3 short-path/fallback temp handling prevent failures on usernames or install paths with spaces. Sanitizes search strings, generates ordinal-swapped & Romaji/synonym candidates, and invokes a user-configured `resolverCommand` (or the bundled `resources/resolver.py` stub) with optional per-ID `Fix Match` overrides (`match_overrides.json`).
  * **Real Python 3 Detection & One-Click Winget Setup**: Verifies real Python 3 interpreters (ignoring Windows Store `WindowsApps` aliases) alongside `mpv.exe` and a reachable resolver command on startup, offering one-click **Install MPV (Winget)** and **Install Python (Winget)** buttons in the conditional warning banner.
* **React + TypeScript + Tailwind CSS Frontend (`anilab_tauri/src/`):**
  * Windows 11 Mica vibrancy (`window-vibrancy`) + CSS `backdrop-filter: blur(20px)` glass panels and ambient mesh gradients.
  * 5-tab top glass navigation (**Latest Episodes** | **Continue Watching** | **Wishlist** | **Calendar** | **Search**) with responsive CSS Grids and direct-resume progress cards (`mm:ss / mm:ss` badge, progress bar, `Info`, and `Remove` actions).
  * Details view with blurred poster hero banner, **Play Next**, **Episodes** picker, **Fix Match / Override Title** (`query` + `Result Index`), **Wishlist** toggle, and **Watch Trailer**.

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
│       ├── DetailsView.tsx           # Hero banner, Play Next, Episodes modal, Fix Match modal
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
        ├── player.rs                 # Silent MPV discovery, resume launcher & progress tracking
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
