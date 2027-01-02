/** What the window wears. src-tauri/src/worn.rs keeps it, as the menu bar needs it with the window closed. */
export interface Look {
  mood: string;
  edition: string;
  /** "Same as this computer": the light mood and the dark one. `mood` counts only without it. */
  pair?: [string, string];
}

/** By their names in look.css. The first of each is worn until another is chosen. */
export const DARK = { dark: "Zest dark", navy: "Night navy", terminal: "Terminal", dusk: "Dusk", contrast: "High contrast", tokyo: "Tokyo night", graphite: "Graphite", rust: "Rust", "blueberry-dark": "Blueberry dark", "chilli-dark": "Chilli dark" };
export const LIGHT = { cream: "Cream", citrus: "Citrus", paper: "Paper", sunset: "Sunset", "blueberry-light": "Blueberry light", "chilli-light": "Chilli light" };
export const EDITIONS = { orange: "Orange", lemon: "Lemon", lime: "Lime", grapefruit: "Grapefruit" };

const NAMES: Record<string, string> = { ...DARK, ...LIGHT, ...EDITIONS };
export const called = (look: Look) => `${look.pair ? look.pair.map(m => NAMES[m]).join(" and ") : NAMES[look.mood]}, ${NAMES[look.edition]}`;

/** The mood that is seen. */
export const shown = (look: Look, macDark: boolean) => (look.pair ? look.pair[macDark ? 1 : 0] : look.mood);

/** A mood was clicked. With "Same as this computer" it fills the light place or the dark one. */
export const pick = (look: Look, mood: string): Look => (look.pair ? { ...look, pair: mood in LIGHT ? [mood, look.pair[1]] : [look.pair[0], mood] } : { ...look, mood });

/** "Same as this computer" ticked or not. The mood worn until now takes its own place; off, what is seen stays. */
export function follow(look: Look, on: boolean, macDark: boolean): Look {
  const { mood, edition } = look;
  return on ? { mood, edition, pair: [mood in LIGHT ? mood : "cream", mood in DARK ? mood : "dark"] } : { mood: shown(look, macDark), edition };
}

export const macDark = () => matchMedia("(prefers-color-scheme: dark)").matches;

let kept: Look = { mood: "dark", edition: "orange" };

/** `null`: nothing was chosen yet. */
export function wear(look: Look | null) {
  kept = look ?? kept;
  Object.assign(document.documentElement.dataset, { mood: shown(kept, macDark()), edition: kept.edition });
}

/** What it wears now. */
export const worn = (): Look => kept;
