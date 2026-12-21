import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft, Film, Heart, ListVideo, Play, Wrench, X } from "lucide-react";
import { AnimeDetails, AnimeSummary, MatchOverride } from "../types";

interface DetailsViewProps {
  animeId: number;
  onBack: () => void;
  inWishlist?: boolean;
  onToggleWishlist?: (anime: AnimeSummary) => void;
}

export const DetailsView: React.FC<DetailsViewProps> = ({
  animeId,
  onBack,
  inWishlist = false,
  onToggleWishlist,
}) => {
  const [details, setDetails] = useState<AnimeDetails | null>(null);
  const [lastWatched, setLastWatched] = useState<string | null>(null);
  const [overrideEntry, setOverrideEntry] = useState<MatchOverride | null>(null);
  const [status, setStatus] = useState<string>("");
  const [loading, setLoading] = useState<boolean>(true);
  const [playing, setPlaying] = useState<boolean>(false);

  const [episodesOpen, setEpisodesOpen] = useState<boolean>(false);
  const [overrideOpen, setOverrideOpen] = useState<boolean>(false);
  const [customQuery, setCustomQuery] = useState<string>("");
  const [matchIndex, setMatchIndex] = useState<string>("");

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setStatus("");
    Promise.all([
      invoke<AnimeDetails>("get_anime_details", { id: animeId }),
      invoke<string | null>("get_last_watched", { animeId }),
      invoke<MatchOverride | null>("get_match_override", { animeId }),
    ])
      .then(([d, lw, ov]) => {
        if (cancelled) return;
        setDetails(d);
        setLastWatched(lw);
        setOverrideEntry(ov);
        setCustomQuery(ov?.query ?? "");
        setMatchIndex(ov?.index != null ? String(ov.index) : "");
      })
      .catch((err) => {
        if (!cancelled) setStatus(String(err));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [animeId]);

  const handlePlay = async (ep: string) => {
    if (!details) return;
    setPlaying(true);
    setStatus(`Resolving Ep ${ep} for "${details.title}"...`);
    const summary: AnimeSummary = {
      id: details.id,
      title: details.title,
      romajiTitle: details.romajiTitle,
      synonyms: details.synonyms,
      posterUrl: details.posterUrl,
      bannerImage: details.bannerImage,
      format: details.format,
      score: details.score,
      latestEpisode: ep,
      premiered: details.premiered,
      status: details.status,
      episodes: details.episodeCount,
      latestReleasedEpisode: details.latestReleasedEpisode,
      description: details.description,
    };
    try {
      const msg = await invoke<string>("play_episode", {
        animeId: details.id,
        title: details.title,
        altTitle: details.romajiTitle ?? null,
        synonyms: details.synonyms,
        episode: ep,
        anime: summary,
        startSeconds: null,
      });
      setLastWatched(ep);
      setStatus(msg);
      setEpisodesOpen(false);
    } catch (err) {
      setStatus(String(err));
    } finally {
      setPlaying(false);
    }
  };

  const handleSaveOverride = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!details) return;
    const parsedIdx = matchIndex.trim() ? Number.parseInt(matchIndex.trim(), 10) : null;
    const ov: MatchOverride = {
      query: customQuery.trim() || null,
      index: Number.isFinite(parsedIdx as number) ? parsedIdx : null,
    };
    try {
      await invoke("save_match_override", { animeId: details.id, overrideEntry: ov });
      setOverrideEntry(ov.query || ov.index != null ? ov : null);
      setOverrideOpen(false);
      setStatus(
        ov.query || ov.index != null
          ? `Saved match override${ov.query ? `: "${ov.query}"` : ""}${ov.index != null ? ` (index ${ov.index})` : ""}`
          : "Cleared custom match override."
      );
    } catch (err) {
      setStatus(String(err));
    }
  };

  if (loading) {
    return (
      <div className="glass-panel rounded-2xl p-8 text-center text-sm text-slate-300">
        Loading anime details...
      </div>
    );
  }

  if (!details) {
    return (
      <div className="glass-panel rounded-2xl p-6 text-sm text-rose-300">
        {status || "Unable to load anime details."}
      </div>
    );
  }

  const nextEp =
    lastWatched && /^\d+$/.test(lastWatched) ? String(Number(lastWatched) + 1) : "1";
  const totalEps = Math.max(1, details.episodeCount ?? 24);
  const heroBg = details.bannerImage || details.posterUrl;

  return (
    <div className="flex flex-col gap-3.5">
      <div className="glass-panel flex items-center gap-3 rounded-2xl px-4 py-2.5">
        <button
          type="button"
          onClick={onBack}
          className="inline-flex items-center gap-1.5 rounded-xl border border-white/15 bg-white/10 px-3 py-1.5 text-xs font-semibold text-white transition hover:bg-violet-500/30"
        >
          <ArrowLeft className="h-4 w-4" />
          Back
        </button>
        <h2 className="truncate text-lg font-bold text-white">{details.title}</h2>
      </div>

      <div className="glass-panel relative overflow-hidden rounded-2xl p-5">
        {heroBg && (
          <img
            src={heroBg}
            alt=""
            className="pointer-events-none absolute inset-0 h-full w-full scale-110 object-cover opacity-25 blur-2xl"
          />
        )}
        <div className="relative z-10 flex flex-col gap-5 sm:flex-row">
          <div className="h-[268px] w-[192px] shrink-0 overflow-hidden rounded-xl border border-white/15 bg-white/5">
            {details.posterUrl ? (
              <img
                src={details.posterUrl}
                alt={details.title}
                className="h-full w-full object-cover"
              />
            ) : (
              <div className="flex h-full items-center justify-center text-xs text-slate-500">
                No Poster
              </div>
            )}
          </div>

          <div className="flex flex-1 flex-col gap-3">
            <div className="flex flex-wrap gap-1.5">
              {details.score && (
                <span className="rounded-lg border border-amber-400/40 bg-amber-500/20 px-2.5 py-1 text-xs font-bold text-amber-200">
                  ★ {details.score}
                </span>
              )}
              {lastWatched && (
                <span className="rounded-lg border border-emerald-400/40 bg-emerald-500/20 px-2.5 py-1 text-xs font-bold text-emerald-200">
                  Last Watched: Ep {lastWatched}
                </span>
              )}
              {details.latestReleasedEpisode != null && (
                <span className="rounded-lg border border-sky-400/40 bg-sky-500/20 px-2.5 py-1 text-xs font-bold text-sky-200">
                  {details.episodeCount != null
                    ? `Released: Ep ${details.latestReleasedEpisode} / ${details.episodeCount}`
                    : `Released: Ep ${details.latestReleasedEpisode}`}
                </span>
              )}
              {(overrideEntry?.query || overrideEntry?.index != null) && (
                <span className="rounded-lg border border-violet-400/40 bg-violet-500/20 px-2.5 py-1 text-xs font-semibold text-violet-200">
                  Override: {overrideEntry.query || details.title}
                  {overrideEntry.index != null ? ` (#${overrideEntry.index})` : ""}
                </span>
              )}
              {[
                details.format,
                details.status,
                details.episodeCount ? `${details.episodeCount} eps` : null,
                details.premiered,
                details.duration,
              ]
                .filter(Boolean)
                .map((pill) => (
                  <span
                    key={pill}
                    className="rounded-lg border border-white/15 bg-white/10 px-2.5 py-1 text-xs font-semibold text-slate-200"
                  >
                    {pill}
                  </span>
                ))}
            </div>

            <div className="max-h-48 overflow-y-auto rounded-xl border border-white/10 bg-black/30 p-3.5 text-sm leading-relaxed text-slate-200">
              {details.description || "No synopsis available."}
            </div>
          </div>
        </div>
      </div>

      <div className="glass-panel flex flex-col gap-2.5 rounded-2xl p-4">
        <div className="flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={playing}
            onClick={() => handlePlay(nextEp)}
            className="inline-flex items-center gap-2 rounded-xl border border-violet-300/50 bg-violet-600/85 px-4 py-2 text-sm font-bold text-white transition hover:bg-violet-500 disabled:opacity-50"
          >
            <Play className="h-4 w-4 fill-current" />
            Play Next (Ep {nextEp})
          </button>

          {details.latestReleasedEpisode != null && (
            <button
              type="button"
              disabled={playing}
              onClick={() => handlePlay(String(details.latestReleasedEpisode))}
              className="inline-flex items-center gap-2 rounded-xl border border-sky-300/50 bg-sky-600/80 px-4 py-2 text-sm font-bold text-white transition hover:bg-sky-500 disabled:opacity-50"
            >
              <Play className="h-4 w-4 fill-current" />
              Watch Latest (Ep {details.latestReleasedEpisode})
            </button>
          )}

          <button
            type="button"
            onClick={() => setEpisodesOpen(true)}
            className="inline-flex items-center gap-2 rounded-xl border border-white/15 bg-white/10 px-3.5 py-2 text-sm font-semibold text-white transition hover:bg-white/15"
          >
            <ListVideo className="h-4 w-4" />
            Episodes
          </button>

          <button
            type="button"
            onClick={() => setOverrideOpen(true)}
            className="inline-flex items-center gap-2 rounded-xl border border-white/15 bg-white/10 px-3.5 py-2 text-sm font-semibold text-white transition hover:bg-white/15"
          >
            <Wrench className="h-4 w-4" />
            Fix Match / Override Title
          </button>

          {onToggleWishlist && (
            <button
              type="button"
              onClick={() =>
                onToggleWishlist({
                  id: details.id,
                  title: details.title,
                  romajiTitle: details.romajiTitle,
                  synonyms: details.synonyms,
                  posterUrl: details.posterUrl,
                  bannerImage: details.bannerImage,
                  format: details.format,
                  score: details.score,
                  premiered: details.premiered,
                  status: details.status,
                  episodes: details.episodeCount,
                  latestReleasedEpisode: details.latestReleasedEpisode,
                  description: details.description,
                })
              }
              className={`inline-flex items-center gap-2 rounded-xl border px-3.5 py-2 text-sm font-semibold transition ${
                inWishlist
                  ? "border-rose-400/50 bg-rose-500/25 text-rose-100 hover:bg-rose-500/35"
                  : "border-white/15 bg-white/10 text-white hover:bg-white/15"
              }`}
            >
              <Heart className={`h-4 w-4 ${inWishlist ? "fill-current" : ""}`} />
              {inWishlist ? "Wishlisted" : "Wishlist"}
            </button>
          )}

          {details.trailerUrl && (
            <button
              type="button"
              onClick={() => invoke("open_external_url", { url: details.trailerUrl })}
              className="inline-flex items-center gap-2 rounded-xl border border-white/15 bg-white/10 px-3.5 py-2 text-sm font-semibold text-white transition hover:bg-white/15"
            >
              <Film className="h-4 w-4" />
              Watch Trailer
            </button>
          )}
        </div>

        {status && <p className="text-xs font-medium text-violet-300">{status}</p>}
      </div>

      {episodesOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
          <div className="glass-panel flex max-h-[75vh] w-full max-w-lg flex-col rounded-2xl p-5">
            <div className="mb-3 flex items-center justify-between">
              <h3 className="text-base font-bold text-white">
                Select Episode — {details.title}
              </h3>
              <button
                type="button"
                onClick={() => setEpisodesOpen(false)}
                className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="grid grid-cols-4 gap-2 overflow-y-auto pr-1 sm:grid-cols-6">
              {Array.from({ length: totalEps }, (_, i) => String(i + 1)).map((ep) => (
                <button
                  key={ep}
                  type="button"
                  disabled={playing}
                  onClick={() => handlePlay(ep)}
                  className={`rounded-xl border px-2 py-2 text-xs font-bold transition ${
                    ep === lastWatched
                      ? "border-emerald-400/60 bg-emerald-500/25 text-emerald-200"
                      : "border-white/15 bg-white/10 text-slate-100 hover:border-violet-400/60 hover:bg-violet-500/30"
                  }`}
                >
                  Ep {ep}
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      {overrideOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
          <form
            onSubmit={handleSaveOverride}
            className="glass-panel flex w-full max-w-md flex-col gap-3 rounded-2xl p-5"
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-bold text-white">Fix Match / Override Title</h3>
              <button
                type="button"
                onClick={() => setOverrideOpen(false)}
                className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <p className="text-xs text-slate-300">
              Saved permanently in match_overrides.json for AniList ID {details.id}. Leave
              blank to clear.
            </p>
            <label className="flex flex-col gap-1 text-xs font-semibold text-slate-200">
              Custom Search Title
              <input
                type="text"
                value={customQuery}
                onChange={(e) => setCustomQuery(e.target.value)}
                placeholder={details.romajiTitle || details.title}
                className="rounded-xl border border-white/15 bg-black/40 px-3 py-2 text-sm text-white focus:border-violet-400 focus:outline-none"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs font-semibold text-slate-200">
              Result Index (1-based)
              <input
                type="number"
                min={1}
                value={matchIndex}
                onChange={(e) => setMatchIndex(e.target.value)}
                placeholder="1 (default)"
                className="rounded-xl border border-white/15 bg-black/40 px-3 py-2 text-sm text-white focus:border-violet-400 focus:outline-none"
              />
            </label>
            <div className="mt-1 flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setOverrideOpen(false)}
                className="rounded-xl border border-white/15 bg-white/10 px-3.5 py-1.5 text-xs font-semibold text-slate-200"
              >
                Cancel
              </button>
              <button
                type="submit"
                className="rounded-xl border border-violet-300/50 bg-violet-600/85 px-4 py-1.5 text-xs font-bold text-white hover:bg-violet-500"
              >
                Save Override
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
};
