import { invoke } from "@tauri-apps/api/core";
import { mount } from "svelte";
import App from "./App.svelte";
import "./look.css";
import { wear, worn, type Look } from "./look.ts";

// Asked before anything is drawn, so that no other mood flashes up. Without an answer the first of each is worn.
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => wear(worn()));
void invoke<Look | null>("look_kept").then(wear, () => {}).then(() => mount(App, { target: document.body }));
