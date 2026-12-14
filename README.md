# AniLab Desktop

A fast, native **Rust + Tauri v2 + React + TypeScript + Tailwind CSS** desktop anime catalog and pluggable **MPV** playback shell. Built for sub-second native startup, featuring an Apple-inspired frosted-glass UI with Windows 11 Mica vibrancy, **AniList GraphQL** feeds (`Latest Episodes`, `Weekly Release Calendar`, `Search`), persistent disk caching, watch-progress tracking, and per-title `Fix Match` overrides.

---

## Highlights & Architecture
* **Native Tauri v2 + Rust Backend (`anilab_tauri/src-tauri/`):**
  * **`anilist.rs` & `storage.rs`**: Queries AniList GraphQL (`https://graphql.anilist.co`) for true chronological `Latest Episodes` (`airingSchedules`, deduplicated and non-adult), a full 7-day `Weekly Release Calendar` (cached by local date `YYYY-MM-DD`), and `Search` (`[SEARCH_MATCH, POPULARITY_DESC]` with English, Romaji, and synonyms). Persists JSON caches under `%LOCALAPPDATA%\AniLabTauri\cache\` for instant stale-while-revalidate startup.
  * **`player.rs`**: Silently locates and launches `mpv.exe` (`CREATE_NO_WINDOW`) with HLS bitrate capping (`--hls-bitrate=3200000`), generous demuxer caching (`--cache=yes --cache-secs=90 --demuxer-max-bytes=120M`), HTTP header forwarding (`Referer`, `User-Agent`), and external audio/subtitle tracks. Persists watch progress in `%LOCALAPPDATA%\AniLabTauri\state.json`.
  * **`resolver.rs`**: Sanitizes search strings, generates ordinal-swapped & Romaji/synonym candidates, and invokes a user-configured `resolverCommand` (or the bundled `resources/resolver.py` stub) with optional per-ID `Fix Match` overrides (`match_overrides.json`).
  * **Startup Environment Health Check**: Automatically checks for `mpv.exe`, `python`, and a reachable resolver command on startup, offering one-click `winget` installation prompts if missing.
* **React + TypeScript + Tailwind CSS Frontend (`anilab_tauri/src/`):**
  * Windows 11 Mica vibrancy (`window-vibrancy`) + CSS `backdrop-filter: blur(20px)` glass panels and ambient mesh gradients.
  * Responsive CSS Grid layout (`Latest Episodes`, Mon–Sun `Calendar` with local release times, debounced `Search` with fuzzy re-ranking).
  * Details view with blurred poster hero banner, **Play Next**, **Episodes** picker, **Fix Match / Override Title** (`query` + `Result Index`), and **Watch Trailer**.

---

## Project Layout

```text
anilab_tauri/
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── src/
│   ├── App.tsx                       # Top glass nav, Latest Episodes, Calendar, Search, Env Banner
│   ├── types.ts
│   └── components/
│       ├── AnimeCard.tsx             # Frosted glass card with lazy poster & local time badge
│       ├── DetailsView.tsx           # Hero banner, Play Next, Episodes modal, Fix Match modal
│       └── SettingsModal.tsx         # MPV path & local resolver command configuration
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json               # Bundle config (MSI + NSIS, resources/resolver.py, icon)
    ├── icons/anilab.ico
    ├── resources/
    │   └── resolver.py               # Public-safe example resolver stub (streams.json lookup)
    └── src/
        ├── anilist.rs                # AniList GraphQL client + disk cache
        ├── lib.rs                    # Tauri commands & Mica vibrancy setup
        ├── models.rs                 # Serde models
        ├── player.rs                 # Silent MPV discovery & launcher
        ├── resolver.rs               # Query sanitizer, candidate builder & resolver runner
        └── storage.rs                # Config, watch state, match_overrides & JSON cache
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
