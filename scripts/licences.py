"""The licences of all libraries inside the released programs: docs/libraries.txt, and docs/libraries-rust.html for Rust's own, as rustc brings it.
Both are in each archive and in the image.

    scripts/licences.py           # write them anew, after Cargo.lock or rust-toolchain.toml has changed
    scripts/licences.py --check   # are they as those say? (CI)

A library that ships no text of its own needs one in scripts/licences/REPOSITORY.txt, taken from there at our version; without one this fails."""
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT, RUST, OURS = ROOT / "docs/libraries.txt", ROOT / "docs/libraries-rust.html", ROOT / "scripts/licences"
NAMED = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)[^/]*$", re.I)
# TrackMe is under the GPL. rama has nothing of its sources: PeetPrint is "re-implemented from observation", says the README beside it
# (rama-net, specifications/fingerprint). Nor is that in our program: no name with "Peet" in a build that keeps the names (25 December 2026).
# zstd is to be had under the BSD licence or the GPL; zstd-sys takes it under the first, and so do we.
LEFT_OUT = {("rama", "docs/thirdparty/licenses/pagpeter-trackme"), ("zstd-sys", "zstd/COPYING")}
# What is released, archives and image.
TARGETS = ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc")


def inside(target, root=ROOT):
    """The packages that end up in the program: none that only build or test it, and no procedural macros."""
    said = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], cwd=root, check=True, stdout=subprocess.PIPE).stdout
    all = json.loads(said)
    deps = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])] for n in all["resolve"]["nodes"]}
    packages = {p["id"]: p for p in all["packages"]}
    seen, todo = set(), [all["resolve"]["root"]]
    while todo:
        id = todo.pop()
        if id not in seen and not any("proc-macro" in t["kind"] for t in packages[id]["targets"]):
            seen.add(id)
            todo += deps[id]
    return [packages[id] for id in seen - set(all["workspace_members"])]  # our own are under our own licences


def notices(name_of_ours="zesty-fault-proxy", root=ROOT, targets=TARGETS, left=LEFT_OUT, kept=OURS):
    """The page, how many libraries and texts it has, and what has no text."""
    all = {(p["name"], p["version"]): p for t in targets for p in inside(t, root)}
    texts, without, heads, left_out = {}, [], [], set(left)
    for (name, version), p in sorted(all.items()):
        title = f"{name} {version}"
        heads.append(f"{title}: {p['license'] or 'see its text'}, {p['repository'] or 'https://crates.io/crates/' + name}")
        folder = pathlib.Path(p["manifest_path"]).parent
        # Also further down, where the C libraries are that some bring along, and what they took from others.
        here = [f.relative_to(folder).as_posix() for f in folder.rglob("*") if f.is_file()]
        left_out -= {(name, f) for f in here}
        files = [folder / f for f in sorted(here) if (NAMED.match(f.split("/")[-1]) and not f.endswith((".rs", ".py")) or "/licenses/" in f) and (name, f) not in left]
        if not any(f.parent == folder for f in files):
            own = kept / f"{(p['repository'] or name).rstrip('/').split('/')[-1]}.txt"
            files = [own, *files] if own.exists() else []
        if not files:
            without.append(f"{title} ({p['license']}, {p['repository']}; {', '.join(p['authors'])})")
        for f in files:
            texts.setdefault(f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip(), []).append(title)
    page = f"The libraries inside {name_of_ours}, and their licences. Made by scripts/licences.py.\n\n" + "\n".join(heads) + "\n"
    page += "".join(f"\n{'=' * 100}\n{', '.join(dict.fromkeys(whose))}\n\n{text}\n" for text, whose in texts.items())
    return page, len(all), len(texts), without, left_out


def main():
    page, libraries, texts, without, left_out = notices()
    if left_out:
        sys.exit(f"left out, and not there any more: {left_out}")
    if without:
        sys.exit(f"{len(without)} without a text, see scripts/licences.py:\n  " + "\n  ".join(without))
    # In ROOT, where rust-toolchain.toml says which Rust.
    root = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
    rust = (pathlib.Path(root) / "share/doc/rust/COPYRIGHT-library.html").read_text(encoding="utf-8")
    for out, wanted in ((OUT, page), (RUST, rust)):
        if sys.argv[1:] != ["--check"]:
            out.write_text(wanted, encoding="utf-8", newline="\n")  # Windows has others of its own
        elif not out.exists() or out.read_text(encoding="utf-8") != wanted:
            sys.exit(f"{out.relative_to(ROOT)} isn't as Cargo.lock and rust-toolchain.toml say: python3 scripts/licences.py")
    print(f"{libraries} libraries, {texts} texts, {len(page) // 1000} KB")


if __name__ == "__main__":
    main()
