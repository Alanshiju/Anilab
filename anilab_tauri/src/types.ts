export interface AnimeSummary {
  id: number;
  title: string;
  romajiTitle?: string | null;
  synonyms: string[];
  posterUrl?: string | null;
  bannerImage?: string | null;
  format?: string | null;
  score?: string | null;
  latestEpisode?: string | null;
  airingAt?: number | null;
  premiered?: string | null;
  status?: string | null;
  episodes?: number | null;
  latestReleasedEpisode?: number | null;
  description?: string | null;
}

export interface AnimeDetails {
  id: number;
  title: string;
  romajiTitle?: string | null;
  englishTitle?: string | null;
  synonyms: string[];
  posterUrl?: string | null;
  bannerImage?: string | null;
  format?: string | null;
  status?: string | null;
  score?: string | null;
  premiered?: string | null;
  duration?: string | null;
  episodeCount?: number | null;
  latestReleasedEpisode?: number | null;
  description?: string | null;
  trailerUrl?: string | null;
  studios: string[];
}

export interface AppConfig {
  mpvPath?: string | null;
  resolverCommand: string[];
}

export interface EnvironmentStatus {
  mpvFound: boolean;
  mpvPath?: string | null;
  pythonFound: boolean;
  resolverConfigured: boolean;
  resolverReachable: boolean;
}

export interface MatchOverride {
  query?: string | null;
  index?: number | null;
}

export interface ContinueWatchingItem {
  anime: AnimeSummary;
  episode: string;
  position: number;
  duration: number;
  updatedAt: number;
}
