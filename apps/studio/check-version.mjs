import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const studio = dirname(fileURLToPath(import.meta.url));
const root = resolve(studio, "../..");
const version = path => readFileSync(path, "utf8").match(/^version = "([^"]+)"$/m)?.[1];
const expected = version(resolve(root, "Cargo.toml"));
const app = JSON.parse(readFileSync(resolve(studio, "package.json"), "utf8")).version;
const tauri = version(resolve(studio, "src-tauri/Cargo.toml"));

if (!expected || app !== expected || tauri !== expected) {
  throw new Error(`version mismatch: root ${expected ?? "missing"}, Studio package.json ${app ?? "missing"}, Studio Cargo.toml ${tauri ?? "missing"}`);
}
console.log(`Studio and CLI versions agree: ${expected}`);
