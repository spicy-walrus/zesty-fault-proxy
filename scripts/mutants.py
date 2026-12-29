"""Mutation testing in parts, each in two steps: first the quick tests, then every test for what those didn't notice.

    cargo mutants --list --in-diff git.diff > wanted.txt                          # which mutants, or:
    cargo mutants --list | scripts/mutants.py again missed.txt... > wanted.txt    # only those that an earlier run missed
    cargo mutants --list --in-diff git.diff | scripts/mutants.py not-windows > wanted.txt   # without what stands under #[cfg(windows)]
    scripts/mutants.py part 0/8 wanted.txt --in-place                             # one part; the rest goes to cargo mutants
    scripts/mutants.py sum 8 part-*                                               # what all parts found, and whether it adds up

A part leaves its folder `mutants.out.part`: each of its mutants is in exactly one of the lists caught, missed, timeout and unviable."""
import collections
import json
import pathlib
import re
import shutil
import subprocess
import sys

VERDICTS = ("caught", "missed", "timeout", "unviable")
PART = pathlib.Path("mutants.out.part")


def lines(path):
    return path.read_text().splitlines() if path.exists() else []


def write(path, names):
    path.write_text("".join(f"{n}\n" for n in names))


def again(paths):
    """A mutant is known by its file and what it changes: the lines have moved since."""
    key = lambda name: re.sub(r"^([^:]+):\d+:\d+: ", r"\1: ", name)
    today = [line.rstrip("\n") for line in sys.stdin]
    missed = {key(name) for p in paths for name in lines(pathlib.Path(p))}
    for gone in sorted(missed - {key(name) for name in today}):
        print(f"::warning::Not in the code any more, so not tried: {gone}", file=sys.stderr)
    found = [name for name in today if key(name) in missed]
    if not found:
        sys.exit("::error::That run missed nothing that is still in the code, so nothing would be tested")
    print(*found, sep="\n")


WINDOWS_ONLY = "#[cfg(windows)]"


def windows_lines(path):
    """The lines under `#[cfg(windows)]`: the attribute's own line, then to where its braces close again, or to the end of a statement
    or an arm without braces. Not for `#[cfg(not(windows))]` or `#[cfg(unix)]`, which are wanted on this system."""
    if not path.exists():
        return set()
    src = path.read_text().splitlines()
    marked = set()
    for i, line in enumerate(src):
        if line.strip() != WINDOWS_ONLY:
            continue
        marked.add(i + 1)
        depth, opened = 0, False
        for j in range(i + 1, len(src)):
            code = re.sub(r'"(?:\\.|[^"\\])*"', '""', src[j]).split("//")[0]
            marked.add(j + 1)
            depth += code.count("{") - code.count("}")
            opened = opened or "{" in code
            if opened and depth <= 0:
                break
            if not opened and code.rstrip().endswith((";", ",")):
                break
    return marked


def windows_only(file, line, name, cache):
    """Whether a mutant stands under `#[cfg(windows)]`. One that replaces a whole function is reported at the first line of its body, which may
    sit in a block for Windows alone while the function is there on every system: then its signature decides."""
    if file not in cache:
        cache[file] = windows_lines(pathlib.Path(file))
    if line not in cache[file]:
        return False
    fn = re.match(r"^replace ([\w:]+) -> ", name)
    if not fn:
        return True
    src = pathlib.Path(file).read_text().splitlines()
    word = fn.group(1).split("::")[-1]
    for k in range(line, 0, -1):
        if re.search(rf"\bfn {word}\b", src[k - 1]):
            return k in cache[file]
    return True


def not_windows():
    """The mutants of the list on stdin, without those that stand under `#[cfg(windows)]`. What was left out is said on stderr."""
    names = [line.rstrip("\n") for line in sys.stdin if line.strip()]
    cache, kept, left = {}, [], []
    for name in names:
        m = re.match(r"^([^:]+):(\d+):\d+: ", name)
        if m and windows_only(m.group(1), int(m.group(2)), name[m.end():], cache):
            left.append(name)
        else:
            kept.append(name)
    print(f"Left out, as they stand under {WINDOWS_ONLY} and this system doesn't build them: {len(left)}", file=sys.stderr)
    for name in left:
        print(f"  {name}", file=sys.stderr)
    if kept:
        print(*kept, sep="\n")


def part(share, wanted, options):
    k, n = map(int, share.split("/"))
    wanted = lines(pathlib.Path(wanted))
    mine = wanted[k::n]
    shutil.rmtree(PART, ignore_errors=True)
    out = PART / "mutants.out"
    out.mkdir(parents=True)
    write(PART / "wanted.txt", wanted)
    # The share is dealt out once, here. With --shard, cargo-mutants 27.1 deals out what --iterate leaves: in the second step a part
    # would get others than in the first, and some would meet no part at all. What isn't ours is therefore named as "caught before":
    # exact names, which also hold where its filters by name don't (`delete field`).
    every = subprocess.run(["cargo", "mutants", "--list"], check=True, stdout=subprocess.PIPE, text=True).stdout.splitlines()
    write(out / "previously_caught.txt", [name for name in every if name not in set(mine)])
    caught, found = [], {}
    # The quick ones are those beside the code and tests/engine.rs: 13 s to build and 6 to run, where all take 24 and 90 (4 processors).
    # Both steps run their tests on the unchanged code first, and end the part if these fail (exit 4). --cargo-arg, not `-- --lib`:
    # that would still build every test file. The profile is in .config/nextest.toml: a test that fails is tried once more.
    for step in (["--cargo-arg=--lib", "--cargo-arg=--test=engine", "--timeout", "60"], ["--timeout", "300"]):
        if set(mine) <= set(caught):
            break
        code = subprocess.run(["cargo", "mutants", "--iterate", "--no-shuffle", "--test-tool=nextest", "--cargo-arg=--profile=mutants", "-o", str(PART), *step, *options]).returncode
        if code not in (0, 2, 3):  # 2: some missed; 3: some out of time
            sys.exit(f"::error::cargo mutants ended with {code}: nothing is known about this part")
        found = {v: lines(out / f"{v}.txt") for v in VERDICTS}
        # Only "caught" holds for good. What could not be built with the quick tests alone is tried again with all of them.
        caught += found["caught"]
        (out / "unviable.txt").unlink(missing_ok=True)
    for v, names in (found | {"caught": caught}).items():
        write(PART / f"{v}.txt", names)
    sys.exit(report([PART], mine))


def report(parts, wanted):
    """The lists of all parts. 1 if a mutant was missed, or has no verdict or two."""
    found = {v: [name for p in parts for name in lines(p / f"{v}.txt")] for v in VERDICTS}
    print(", ".join(f"{len(found[v])} {v}" for v in VERDICTS), f"of {len(wanted)}")
    for v, title in (("missed", "Missed"), ("timeout", "Out of time, counted as detected")):
        print(f"{title}:", *found[v], sep="\n  ")
    verdicts, due = collections.Counter(name for v in VERDICTS for name in found[v]), collections.Counter(wanted)
    for name in sorted((verdicts | due).keys()):
        if verdicts[name] != due[name]:
            print(f"::error::{verdicts[name]} verdicts, not {due[name]}: {name}")
    return int(bool(found["missed"]) or verdicts != due)


def noticed(parts):
    """Which test files noticed a mutant, to look at: one that notices hardly anything else in that source file may have failed by itself."""
    by = {}
    for log in (p / o for p in parts for o in ("mutants.out", "mutants.out.old")):
        for x in json.loads((log / "outcomes.json").read_text())["outcomes"] if (log / "outcomes.json").exists() else []:
            if x["summary"] == "CaughtMutant":
                text = (log / x["log_path"]).read_text(errors="replace")
                by[x["scenario"]["Mutant"]["name"]] = set(re.findall(r"^ *TRY 2 (?!PASS|START|LEAK)\S+ +\[.*?\] +\(.*?\) +(\S+) (\S+)", text, re.M))
    count = collections.Counter((name.split(":")[0], file) for name, tests in by.items() for file in {f for f, _ in tests})
    print("Noticed by, for each source file:")
    for (source, file), n in sorted(count.items()):
        print(f"  {source}: {file} {n}")
    print("Worth a look, as no other test file noticed them and this one noticed at most three in that source file:")
    for name, tests in sorted(by.items()):
        files = {f for f, _ in tests}
        if "fault-proxy" not in files and all(count[name.split(":")[0], f] <= 3 for f in files):
            print(f"  {name} | {', '.join(sorted(' '.join(t) for t in tests)) or 'no test named'}")


def total(n, parts):
    parts = [pathlib.Path(p) for p in parts]
    wanted = [lines(p / "wanted.txt") for p in parts]
    if len(parts) != int(n) or any(w != wanted[0] for w in wanted) or not all((p / "wanted.txt").exists() for p in parts):
        sys.exit(f"::error::{len(parts)} parts, not {n}, or they didn't deal out the same mutants: nothing is known")
    code = report(parts, wanted[0])
    noticed(parts)
    sys.exit(code)


match sys.argv[1:]:
    case ["again", *paths]:
        again(paths)
    case ["part", share, wanted, *options]:
        part(share, wanted, options)
    case ["sum", n, *parts]:
        total(n, parts)
    case ["not-windows"]:
        not_windows()
    case _:
        sys.exit(__doc__)
