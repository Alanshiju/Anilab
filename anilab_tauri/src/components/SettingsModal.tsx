import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-react";
import { AppConfig } from "../types";

interface SettingsModalProps {
  open: boolean;
  onClose: () => void;
}

function splitCommandArgs(raw: string): string[] {
  const args: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let inToken = false;
  for (const ch of raw) {
    if (quote) {
      if (ch === quote) {
        quote = null;
      } else {
        cur += ch;
      }
    } else if (ch === '"' || ch === "'") {
      quote = ch;
      inToken = true;
    } else if (/\s/.test(ch)) {
      if (inToken) {
        args.push(cur);
        cur = "";
        inToken = false;
      }
    } else {
      cur += ch;
      inToken = true;
    }
  }
  if (inToken) args.push(cur);
  return args;
}

function joinCommandArgs(args: string[]): string {
  return args.map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(" ");
}

export const SettingsModal: React.FC<SettingsModalProps> = ({ open, onClose }) => {
  const [mpvPath, setMpvPath] = useState("");
  const [resolverCmd, setResolverCmd] = useState("");
  const [savedMsg, setSavedMsg] = useState("");

  useEffect(() => {
    if (!open) return;
    setSavedMsg("");
    invoke<AppConfig>("get_config").then((cfg) => {
      setMpvPath(cfg.mpvPath ?? "");
      setResolverCmd(joinCommandArgs(cfg.resolverCommand ?? []));
    });
  }, [open]);

  if (!open) return null;

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const parts = splitCommandArgs(resolverCmd.trim());
    try {
      await invoke("save_config", {
        config: {
          mpvPath: mpvPath.trim() || null,
          resolverCommand: parts,
        },
      });
      setSavedMsg("Settings saved.");
      setTimeout(onClose, 400);
    } catch (err) {
      setSavedMsg(String(err));
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm">
      <form
        onSubmit={handleSave}
        className="glass-panel flex w-full max-w-lg flex-col gap-3.5 rounded-2xl p-5"
      >
        <div className="flex items-center justify-between">
          <h3 className="text-base font-bold text-white">Player & Resolver Settings</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <label className="flex flex-col gap-1 text-xs font-semibold text-slate-200">
          MPV Executable Path (optional override)
          <input
            type="text"
            value={mpvPath}
            onChange={(e) => setMpvPath(e.target.value)}
            placeholder="Auto-detected from sidecar / Scoop / PATH"
            className="rounded-xl border border-white/15 bg-black/40 px-3 py-2 text-sm text-white focus:border-violet-400 focus:outline-none"
          />
        </label>

        <label className="flex flex-col gap-1 text-xs font-semibold text-slate-200">
          Local Resolver Command (space-separated)
          <input
            type="text"
            value={resolverCmd}
            onChange={(e) => setResolverCmd(e.target.value)}
            placeholder="e.g. python C:\path\to\resolver.py"
            className="rounded-xl border border-white/15 bg-black/40 px-3 py-2 text-sm text-white focus:border-violet-400 focus:outline-none"
          />
        </label>

        {savedMsg && <p className="text-xs text-violet-300">{savedMsg}</p>}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl border border-white/15 bg-white/10 px-3.5 py-1.5 text-xs font-semibold text-slate-200"
          >
            Close
          </button>
          <button
            type="submit"
            className="rounded-xl border border-violet-300/50 bg-violet-600/85 px-4 py-1.5 text-xs font-bold text-white hover:bg-violet-500"
          >
            Save
          </button>
        </div>
      </form>
    </div>
  );
};
