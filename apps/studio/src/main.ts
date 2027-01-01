import { invoke } from "@tauri-apps/api/core";
import { mount } from "svelte";
import App from "./App.svelte";
import { asBuilt, draw, png } from "./dock.ts";
import "./look.css";
import { wear, worn, type Look } from "./look.ts";

// Asked before anything is drawn, so that no other mood flashes up. Without an answer the first of each is worn.
// Whatever changes what is worn, the Dock's icon follows. If it fails, the Dock keeps what it has.
new MutationObserver(() => {
  const style = getComputedStyle(document.documentElement);
  void (async () => invoke("dock", { png: asBuilt(worn()) ? null : await png(draw(name => style.getPropertyValue(`--${name}`).trim())) }))().catch(() => {});
}).observe(document.documentElement, { attributeFilter: ["data-mood", "data-edition"] });
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => wear(worn()));
void invoke<Look | null>("look_kept").then(wear, () => {}).then(() => mount(App, { target: document.body }));
