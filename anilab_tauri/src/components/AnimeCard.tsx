import React from "react";
import { AnimeSummary } from "../types";

interface AnimeCardProps {
  item: AnimeSummary;
  onSelect: (id: number) => void;
  showTime?: boolean;
}

export function formatLocalTime(epochSecs: number): string {
  const dt = new Date(epochSecs * 1000);
  const h = dt.getHours();
  const m = dt.getMinutes().toString().padStart(2, "0");
  const hour12 = h % 12 || 12;
  const ampm = h < 12 ? "AM" : "PM";
  return `${hour12}:${m} ${ampm}`;
}

export const AnimeCard: React.FC<AnimeCardProps> = ({
  item,
  onSelect,
  showTime = false,
}) => {
  return (
    <button
      type="button"
      onClick={() => onSelect(item.id)}
      className="group glass-panel flex flex-col rounded-2xl p-2.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-violet-400/60 hover:bg-[#262a42]/75 focus:outline-none focus:ring-2 focus:ring-violet-400/50"
    >
      <div className="relative aspect-[3/4.15] w-full overflow-hidden rounded-xl bg-white/5">
        {item.posterUrl ? (
          <img
            src={item.posterUrl}
            alt={item.title}
            loading="lazy"
            className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
          />
        ) : (
          <div className="flex h-full items-center justify-center text-xs text-slate-500">
            No Poster
          </div>
        )}
      </div>

      <h3
        title={item.title}
        className="mt-2.5 h-10 line-clamp-2 text-[13px] font-bold leading-snug text-slate-100"
      >
        {item.title}
      </h3>

      <div className="mt-1.5 flex flex-wrap items-center gap-1">
        {item.score && (
          <span className="rounded-md border border-amber-400/40 bg-amber-500/20 px-1.5 py-0.5 text-[10.5px] font-bold text-amber-200">
            ★ {item.score}
          </span>
        )}
        {item.format && (
          <span className="rounded-md border border-white/15 bg-white/10 px-1.5 py-0.5 text-[10.5px] font-semibold text-slate-200">
            {item.format}
          </span>
        )}
        {item.latestEpisode && (
          <span className="rounded-md border border-white/15 bg-white/10 px-1.5 py-0.5 text-[10.5px] font-semibold text-slate-200">
            Ep {item.latestEpisode}
          </span>
        )}
        {showTime && item.airingAt && (
          <span className="rounded-md border border-sky-400/40 bg-sky-500/20 px-1.5 py-0.5 text-[10.5px] font-bold text-sky-200">
            {formatLocalTime(item.airingAt)}
          </span>
        )}
      </div>
    </button>
  );
};
