export type News =
  | { state: "current"; ours: string }
  | { state: "update"; ours: string; version: string; command: string | null }
  | { state: "trial"; ours: string; latest: string };
