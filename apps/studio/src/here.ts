/** Where the page is running. */
export function where(platform: string) {
  const mac = platform.startsWith("Mac");
  const windows = platform.startsWith("Win");
  return { mac, HERE: mac ? "this Mac" : "this computer", BAR: mac ? "the menu bar" : windows ? "the system tray" : "the top bar" };
}

const here = where(globalThis.navigator?.platform ?? "MacIntel");
export const { mac, HERE, BAR } = here;
export const held = (e: KeyboardEvent) => (mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey);
