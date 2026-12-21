import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  AlertTriangle,
  Calendar,
  Clock,
  Download,
  Flame,
  Heart,
  Info,
  Loader2,
  Play,
  RefreshCw,
  Search,
  Settings,
  X,
} from "lucide-react";
import { AnimeCard } from "./components/AnimeCard";
import { DetailsView } from "./components/DetailsView";
import { SettingsModal } from "./components/SettingsModal";
import { AnimeSummary, ContinueWatchingItem, EnvironmentStatus } from "./types";

type Tab = "latest" | "continue" | "wishlist" | "calendar" | "search";

const WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;

function getTodayWeekdayIndex(): number {
  return (new Date().getDay() + 6) % 7;
}

function getLocalWeekRange(): { weekStart: number; weekEnd: number; dateKey: string } {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  const dateKey = `${y}-${m}-${d}`;

  const mon = new Date(now);
  mon.setDate(now.getDate() - getTodayWeekdayIndex());
  mon.setHours(0, 0, 0, 0);
  const nextMon = new Date(mon);
  nextMon.setDate(mon.getDate() + 7);
  return {
    weekStart: Math.floor(mon.getTime() / 1000),
    weekEnd: Math.floor(nextMon.getTime() / 1000),
    dateKey,
  };
}

function formatDuration(secs: number): string {
  const total = Math.max(0, Math.floor(secs));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

function fuzzyScore(item: AnimeSummary, query: string): number {
  const q = query.trim().toLowerCase();
  if (!q) return 0;
  const haystacks = [item.title, item.romajiTitle ?? "", ...item.synonyms]
    .map((s) => s.toLowerCase())
    .filter(Boolean);
  if (haystacks.some((h) => h === q)) return 100;
  if (haystacks.some((h) => h.startsWith(q))) return 75;
  if (haystacks.some((h) => h.includes(q))) return 50;
  const tokens = q.split(/\s+/).filter(Boolean);
  const hits = tokens.filter((t) => haystacks.some((h) => h.includes(t))).length;
  return hits * 15;
}

export function App() {
  const [tab, setTab] = useState<Tab>("latest");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [envStatus, setEnvStatus] = useState<EnvironmentStatus | null>(null);

  const [latest, setLatest] = useState<AnimeSummary[]>([]);
  const [latestStatus, setLatestStatus] = useState("Loading latest episodes...");

  const [continueList, setContinueList] = useState<ContinueWatchingItem[]>([]);
  const [resumingId, setResumingId] = useState<number | null>(null);
  const [resumeError, setResumeError] = useState<string>("");

  const [wishlist, setWishlist] = useState<AnimeSummary[]>([]);

  const [calendarItems, setCalendarItems] = useState<AnimeSummary[]>([]);
  const [selectedDay, setSelectedDay] = useState<number>(getTodayWeekdayIndex);
  const [calendarStatus, setCalendarStatus] = useState("Loading weekly calendar...");

  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<AnimeSummary[]>([]);
  const [searchStatus, setSearchStatus] = useState("Enter an anime title to search.");

  const wishlistIds = useMemo(
    () => new Set(wishlist.map((w) => w.id)),
    [wishlist]
  );

  const refreshEnvironment = useCallback(async () => {
    try {
      const status = await invoke<EnvironmentStatus>("check_environment");
      setEnvStatus(status);
    } catch {
      // ignore outside Tauri
    }
  }, []);

  const loadWishlist = useCallback(async () => {
    try {
      const items = await invoke<AnimeSummary[]>("get_wishlist");
      setWishlist(items);
    } catch {
      // ignore
    }
  }, []);

  const loadContinueWatching = useCallback(async () => {
    try {
      const items = await invoke<ContinueWatchingItem[]>("get_continue_watching");
      setContinueList(items);
    } catch {
      // ignore
    }
  }, []);

  const handleToggleWishlist = useCallback(async (anime: AnimeSummary) => {
    try {
      const updated = await invoke<AnimeSummary[]>("toggle_wishlist", { anime });
      setWishlist(updated);
    } catch {
      // ignore
    }
  }, []);

  const handleDirectResume = useCallback(async (entry: ContinueWatchingItem) => {
    setResumingId(entry.anime.id);
    setResumeError("");
    try {
      await invoke<string>("play_episode", {
        animeId: entry.anime.id,
        title: entry.anime.title,
        altTitle: entry.anime.romajiTitle ?? null,
        synonyms: entry.anime.synonyms,
        episode: entry.episode,
        anime: entry.anime,
        startSeconds: entry.position,
      });
    } catch (err) {
      setResumeError(String(err));
    } finally {
      setResumingId(null);
    }
  }, []);

  const handleRemoveContinue = useCallback(async (animeId: number) => {
    try {
      const updated = await invoke<ContinueWatchingItem[]>("remove_continue_watching", {
        animeId,
      });
      setContinueList(updated);
    } catch {
      // ignore
    }
  }, []);

  const loadLatest = useCallback(async (force = false) => {
    if (!force) {
      try {
        const cached = await invoke<AnimeSummary[] | null>("get_cached_latest");
        if (cached && cached.length > 0) {
          setLatest(cached);
          setLatestStatus(`Latest Episodes (${cached.length})`);
        }
      } catch {
        // ignore cache read error
      }
    } else {
      setLatestStatus("Refreshing latest episodes...");
    }

    try {
      const fresh = await invoke<AnimeSummary[]>("get_latest_episodes", { force });
      setLatest(fresh);
      setLatestStatus(`Latest Episodes (${fresh.length})`);
    } catch (err) {
      setLatestStatus(`Catalog unavailable: ${err}`);
    }
  }, []);

  const loadCalendar = useCallback(async (force = false) => {
    const { weekStart, weekEnd, dateKey } = getLocalWeekRange();
    if (!force) {
      try {
        const cached = await invoke<AnimeSummary[] | null>("get_cached_calendar", {
          dateKey,
        });
        if (cached && cached.length > 0) {
          setCalendarItems(cached);
          setCalendarStatus(`${cached.length} episodes this week`);
        }
      } catch {
        // ignore cache read error
      }
    } else {
      setCalendarStatus("Refreshing weekly calendar...");
    }

    try {
      const fresh = await invoke<AnimeSummary[]>("get_weekly_calendar", {
        weekStart,
        weekEnd,
        dateKey,
        force,
      });
      setCalendarItems(fresh);
      setCalendarStatus(`${fresh.length} episodes this week`);
    } catch (err) {
      setCalendarStatus(`Calendar unavailable: ${err}`);
    }
  }, []);

  useEffect(() => {
    refreshEnvironment();
    loadLatest(false);
    loadCalendar(false);
    loadWishlist();
    loadContinueWatching();

    const unlistenPromise = listen("continue-watching-updated", () => {
      loadContinueWatching();
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [refreshEnvironment, loadLatest, loadCalendar, loadWishlist, loadContinueWatching]);

  useEffect(() => {
    const q = searchQuery.trim();
    if (!q) {
      setSearchResults([]);
      setSearchStatus("Enter an anime title to search.");
      return;
    }
    setSearchStatus(`Searching "${q}"...`);
    const timer = setTimeout(async () => {
      try {
        const res = await invoke<AnimeSummary[]>("search_anime", { query: q });
        const ranked = [...res].sort((a, b) => fuzzyScore(b, q) - fuzzyScore(a, q));
        setSearchResults(ranked);
        setSearchStatus(`${ranked.length} results for "${q}"`);
      } catch (err) {
        setSearchStatus(`Search error: ${err}`);
      }
    }, 300);
    return () => clearTimeout(timer);
  }, [searchQuery]);

  const dayReleases = useMemo(() => {
    return calendarItems
      .filter((it) => {
        if (!it.airingAt) return false;
        const idx = (new Date(it.airingAt * 1000).getDay() + 6) % 7;
        return idx === selectedDay;
      })
      .sort((a, b) => (a.airingAt ?? 0) - (b.airingAt ?? 0));
  }, [calendarItems, selectedDay]);

  const navTabs: { id: Tab; label: string; icon: typeof Flame }[] = [
    { id: "latest", label: "Latest Episodes", icon: Flame },
    { id: "continue", label: "Continue Watching", icon: Clock },
    { id: "wishlist", label: "Wishlist", icon: Heart },
    { id: "calendar", label: "Calendar", icon: Calendar },
    { id: "search", label: "Search", icon: Search },
  ];

  return (
    <div className="ambient-bg flex h-screen flex-col overflow-hidden p-4">
      <header className="glass-panel mb-3.5 flex shrink-0 flex-wrap items-center justify-between gap-3 rounded-2xl px-4 py-2.5">
        <div className="flex items-center gap-2.5">
          <div className="flex h-7 w-7 items-center justify-center rounded-lg bg-gradient-to-br from-violet-500 to-sky-400 text-xs font-black text-white shadow">
            A
          </div>
          <span className="text-base font-bold tracking-tight text-white">
            AniLab Desktop
          </span>
        </div>

        <nav className="flex flex-wrap items-center gap-1 rounded-xl border border-white/10 bg-black/40 p-1">
          {navTabs.map(({ id, label, icon: Icon }) => {
            const active = tab === id && selectedId === null;
            return (
              <button
                key={id}
                type="button"
                onClick={() => {
                  setSelectedId(null);
                  setTab(id);
                }}
                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition ${
                  active
                    ? "border border-violet-300/40 bg-violet-600/50 text-white"
                    : "text-slate-400 hover:text-white"
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {label}
              </button>
            );
          })}
        </nav>

        <button
          type="button"
          onClick={() => setSettingsOpen(true)}
          title="Settings"
          className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/10 px-3 py-1.5 text-xs font-semibold text-slate-200 transition hover:bg-white/15"
        >
          <Settings className="h-3.5 w-3.5" />
          Settings
        </button>
      </header>

      {envStatus && (!envStatus.mpvFound || !envStatus.pythonFound || !envStatus.resolverReachable) && (
        <div className="glass-panel mb-3.5 flex shrink-0 flex-wrap items-center justify-between gap-3 rounded-2xl border-amber-400/35 bg-amber-500/10 px-4 py-2.5 text-xs">
          <div className="flex items-center gap-2 text-amber-200">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-300" />
            <span>
              {[
                !envStatus.mpvFound ? "MPV (mpv.exe) not found" : null,
                !envStatus.pythonFound ? "Python 3 not found" : null,
                !envStatus.resolverReachable
                  ? envStatus.resolverConfigured
                    ? "Configured resolver command not found"
                    : "No resolver command reachable"
                  : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {!envStatus.mpvFound && (
              <button
                type="button"
                onClick={async () => {
                  try {
                    await invoke("install_mpv");
                  } catch {
                    // ignore
                  }
                }}
                className="inline-flex items-center gap-1.5 rounded-xl border border-amber-300/40 bg-amber-500/25 px-3 py-1 font-semibold text-amber-100 transition hover:bg-amber-500/35"
              >
                <Download className="h-3.5 w-3.5" />
                Install MPV (Winget)
              </button>
            )}
            {!envStatus.pythonFound && (
              <button
                type="button"
                onClick={async () => {
                  try {
                    await invoke("install_python");
                  } catch {
                    // ignore
                  }
                }}
                className="inline-flex items-center gap-1.5 rounded-xl border border-amber-300/40 bg-amber-500/25 px-3 py-1 font-semibold text-amber-100 transition hover:bg-amber-500/35"
              >
                <Download className="h-3.5 w-3.5" />
                Install Python (Winget)
              </button>
            )}
            <button
              type="button"
              onClick={refreshEnvironment}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/10 px-3 py-1 font-semibold text-white transition hover:bg-white/15"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Recheck
            </button>
            {!envStatus.resolverReachable && (
              <button
                type="button"
                onClick={() => setSettingsOpen(true)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-violet-300/40 bg-violet-500/30 px-3 py-1 font-semibold text-white transition hover:bg-violet-500/45"
              >
                <Settings className="h-3.5 w-3.5" />
                Configure in Settings
              </button>
            )}
          </div>
        </div>
      )}

      <main className="min-h-0 flex-1 overflow-y-auto pr-1">
        {selectedId !== null ? (
          <DetailsView
            animeId={selectedId}
            onBack={() => setSelectedId(null)}
            inWishlist={wishlistIds.has(selectedId)}
            onToggleWishlist={handleToggleWishlist}
          />
        ) : tab === "latest" ? (
          <section className="flex flex-col gap-3">
            <div className="glass-panel flex items-center justify-between rounded-2xl px-4 py-2.5">
              <span className="text-sm font-bold text-white">{latestStatus}</span>
              <button
                type="button"
                onClick={() => loadLatest(true)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/10 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-violet-500/30"
              >
                <RefreshCw className="h-3.5 w-3.5" />
                Refresh
              </button>
            </div>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-4">
              {latest.map((item) => (
                <AnimeCard
                  key={item.id}
                  item={item}
                  onSelect={setSelectedId}
                  inWishlist={wishlistIds.has(item.id)}
                  onToggleWishlist={handleToggleWishlist}
                />
              ))}
            </div>
          </section>
        ) : tab === "continue" ? (
          <section className="flex flex-col gap-3">
            <div className="glass-panel flex items-center justify-between rounded-2xl px-4 py-2.5">
              <span className="text-sm font-bold text-white">
                Continue Watching ({continueList.length})
              </span>
              {resumeError && (
                <span className="text-xs font-medium text-rose-300">{resumeError}</span>
              )}
            </div>
            {continueList.length === 0 ? (
              <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-400">
                No in-progress episodes yet. Close MPV mid-episode to save your exact resume timestamp.
              </div>
            ) : (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-4">
                {continueList.map((entry) => {
                  const pct =
                    entry.duration > 0
                      ? Math.min(100, Math.max(0, (entry.position / entry.duration) * 100))
                      : 0;
                  const isResuming = resumingId === entry.anime.id;
                  return (
                    <div
                      key={entry.anime.id}
                      role="button"
                      tabIndex={0}
                      onClick={() => handleDirectResume(entry)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" || e.key === " ") {
                          e.preventDefault();
                          handleDirectResume(entry);
                        }
                      }}
                      className="group glass-panel flex cursor-pointer flex-col rounded-2xl p-2.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-violet-400/60 hover:bg-[#262a42]/75"
                    >
                      <div className="relative aspect-[3/4.15] w-full overflow-hidden rounded-xl bg-white/5">
                        {entry.anime.posterUrl ? (
                          <img
                            src={entry.anime.posterUrl}
                            alt={entry.anime.title}
                            loading="lazy"
                            className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                          />
                        ) : (
                          <div className="flex h-full items-center justify-center text-xs text-slate-500">
                            No Poster
                          </div>
                        )}

                        <div className="absolute inset-0 flex items-center justify-center bg-black/35 opacity-0 transition group-hover:opacity-100">
                          {isResuming ? (
                            <Loader2 className="h-9 w-9 animate-spin text-violet-300" />
                          ) : (
                            <div className="rounded-full border border-white/25 bg-violet-600/85 p-3 text-white shadow-lg">
                              <Play className="h-5 w-5 fill-current" />
                            </div>
                          )}
                        </div>

                        {isResuming && (
                          <div className="absolute inset-0 flex items-center justify-center bg-black/50">
                            <Loader2 className="h-9 w-9 animate-spin text-violet-300" />
                          </div>
                        )}

                        <div className="absolute right-2 top-2 flex gap-1 opacity-0 transition group-hover:opacity-100">
                          <button
                            type="button"
                            title="Details"
                            onClick={(e) => {
                              e.stopPropagation();
                              setSelectedId(entry.anime.id);
                            }}
                            className="rounded-full border border-white/20 bg-black/55 p-1.5 text-slate-200 backdrop-blur-md hover:bg-black/80"
                          >
                            <Info className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            title="Remove"
                            onClick={(e) => {
                              e.stopPropagation();
                              handleRemoveContinue(entry.anime.id);
                            }}
                            className="rounded-full border border-white/20 bg-black/55 p-1.5 text-slate-200 backdrop-blur-md hover:bg-rose-600/80"
                          >
                            <X className="h-3.5 w-3.5" />
                          </button>
                        </div>

                        <div className="absolute inset-x-0 bottom-0 h-1.5 bg-black/60">
                          <div
                            className="h-full bg-violet-500 transition-all"
                            style={{ width: `${pct}%` }}
                          />
                        </div>
                      </div>

                      <h3
                        title={entry.anime.title}
                        className="mt-2.5 h-10 line-clamp-2 text-[13px] font-bold leading-snug text-slate-100"
                      >
                        {entry.anime.title}
                      </h3>

                      <div className="mt-1.5 flex flex-wrap items-center gap-1">
                        <span className="rounded-md border border-violet-400/40 bg-violet-500/25 px-1.5 py-0.5 text-[10.5px] font-bold text-violet-200">
                          Ep {entry.episode}
                        </span>
                        <span className="rounded-md border border-white/15 bg-white/10 px-1.5 py-0.5 text-[10.5px] font-semibold text-slate-200">
                          {entry.duration > 0
                            ? `${formatDuration(entry.position)} / ${formatDuration(entry.duration)}`
                            : formatDuration(entry.position)}
                        </span>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>
        ) : tab === "wishlist" ? (
          <section className="flex flex-col gap-3">
            <div className="glass-panel flex items-center justify-between rounded-2xl px-4 py-2.5">
              <span className="text-sm font-bold text-white">
                Wishlist ({wishlist.length})
              </span>
            </div>
            {wishlist.length === 0 ? (
              <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-400">
                Your wishlist is empty. Click the heart icon on any anime card to save it here.
              </div>
            ) : (
              <div className="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-4">
                {wishlist.map((item) => (
                  <AnimeCard
                    key={item.id}
                    item={item}
                    onSelect={setSelectedId}
                    inWishlist
                    onToggleWishlist={handleToggleWishlist}
                  />
                ))}
              </div>
            )}
          </section>
        ) : tab === "calendar" ? (
          <section className="flex flex-col gap-3">
            <div className="glass-panel flex flex-wrap items-center justify-between gap-2 rounded-2xl px-4 py-2.5">
              <span className="text-sm font-bold text-white">
                {WEEKDAYS[selectedDay]} ({dayReleases.length}) — {calendarStatus}
              </span>
              <div className="flex items-center gap-1 rounded-xl border border-white/10 bg-black/40 p-1">
                {WEEKDAYS.map((day, idx) => (
                  <button
                    key={day}
                    type="button"
                    onClick={() => setSelectedDay(idx)}
                    className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition ${
                      selectedDay === idx
                        ? "border border-violet-300/40 bg-violet-600/50 text-white"
                        : "text-slate-400 hover:text-white"
                    }`}
                  >
                    {day}
                  </button>
                ))}
              </div>
              <button
                type="button"
                onClick={() => loadCalendar(true)}
                className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/10 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-violet-500/30"
              >
                <RefreshCw className="h-3.5 w-3.5" />
                Refresh
              </button>
            </div>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-4">
              {dayReleases.map((item) => (
                <AnimeCard
                  key={`${item.id}-${item.latestEpisode}-${item.airingAt}`}
                  item={item}
                  onSelect={setSelectedId}
                  showTime
                  inWishlist={wishlistIds.has(item.id)}
                  onToggleWishlist={handleToggleWishlist}
                />
              ))}
            </div>
          </section>
        ) : (
          <section className="flex flex-col gap-3">
            <div className="glass-panel flex items-center gap-3 rounded-2xl px-4 py-2.5">
              <Search className="h-4 w-4 text-slate-400" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search English, Romaji, or synonym title..."
                className="w-full bg-transparent text-sm text-white placeholder-slate-400 focus:outline-none"
                autoFocus
              />
            </div>
            <p className="px-1 text-xs font-medium text-slate-300">{searchStatus}</p>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(185px,1fr))] gap-4">
              {searchResults.map((item) => (
                <AnimeCard
                  key={item.id}
                  item={item}
                  onSelect={setSelectedId}
                  inWishlist={wishlistIds.has(item.id)}
                  onToggleWishlist={handleToggleWishlist}
                />
              ))}
            </div>
          </section>
        )}
      </main>

      <SettingsModal
        open={settingsOpen}
        onClose={() => {
          setSettingsOpen(false);
          refreshEnvironment();
        }}
      />
    </div>
  );
}

export default App;
