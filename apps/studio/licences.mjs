// licences.mjs: the notices of all libraries inside the two programs, plus the app's runtime packages, for the current system.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";

const here = import.meta.dirname, host = execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.*)$/m)[1];
/** name, version, licence, home and folder of what ends up in the program: no tools for building, no tests. */
function crates(manifest) {
  const all = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", host, "--manifest-path", manifest], { encoding: "utf8", maxBuffer: 2 ** 28 }));
  const nodes = new Map(all.resolve.nodes.map((n) => [n.id, n])), inside = new Set(), next = [all.resolve.root];
  for (let id; (id = next.pop()); ) {
    if (inside.has(id)) continue;
    inside.add(id);
    next.push(...nodes.get(id).deps.filter((d) => d.dep_kinds.some((k) => k.kind === null)).map((d) => d.pkg));
  }
  // Procedural macros run while building, and nothing of them is in the program.
  return all.packages.filter((p) => inside.has(p.id) && p.source && !p.targets.some((t) => t.kind.includes("proc-macro"))).map((p) => ({ name: p.name, version: p.version, by: p.authors.join(", "), licence: p.license ?? "", home: p.repository ?? `https://crates.io/crates/${p.name}`, folder: dirname(p.manifest_path) }));
}
const page = Object.keys(JSON.parse(readFileSync(join(here, "package.json"), "utf8")).dependencies).map((name) => {
  const folder = join(here, "node_modules", name), p = JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
  return { name, version: p.version, licence: p.license, home: p.homepage ?? `https://www.npmjs.com/package/${name}`, folder };
});
// ipstack is our own copy, with two faults mended.
const ours = [{ name: "ipstack", version: "our copy", licence: "Apache-2.0", home: "https://github.com/narrowlink/ipstack", folder: join(here, "../../vendor/ipstack") }];
const all = new Map([...crates(join(here, "src-tauri/Cargo.toml")), ...crates(join(here, "../../Cargo.toml")), ...page, ...ours].map((p) => [`${p.name} ${p.version}`, p]));

const texts = new Map(), bare = [];
for (const [title, p] of [...all].sort()) {
  const { licence, folder } = p;
  const files = readdirSync(folder).filter((f) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f)).filter((f) => existsSync(join(folder, f)));
  if (!licence && !files.length) throw new Error(`${title} has no licence`);
  if (!files.length) bare.push(p.by ? `${title} (${p.by})` : title);
  for (const f of files) {
    let text;
    try { text = readFileSync(join(folder, f), "utf8").trim(); } catch { continue; } // a folder of that name
    texts.set(text, [...(texts.get(text) ?? []), title]);
  }
}
console.log(`The libraries inside zesty Studio and zesty-fault-proxy, and their licences. Those under MPL-2.0 are used unchanged; their source is at the address beside them.\n`);
for (const [title, p] of [...all].sort()) console.log(`${title}: ${p.licence}, ${p.home}`);
if (bare.length) console.log(`\nWithout a text of their own, so only their licence's name above, and here who made them: ${bare.join("; ")}`);
for (const [text, whose] of texts) console.log(`\n${"=".repeat(100)}\n${whose.join(", ")}\n\n${text}`);
