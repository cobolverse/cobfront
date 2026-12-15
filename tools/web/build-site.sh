#!/bin/sh
# Build the GitHub Pages site into build/site (or $1): the static pages in web/site,
# the front end compiled to WebAssembly (web/wasm), the examples and data/site.json.
#
# Every example is a real file: web/site/examples/*.cbl (copybooks next to them, so cobc
# finds them too: CI round-trips these through GnuCOBOL) and the differential-test
# programs in tests/programs and tests/pp, as they are.
set -eu
cd "$(dirname "$0")/../.."
OUT=${1:-build/site}

rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown \
  || rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown --manifest-path web/wasm/Cargo.toml
WASM=web/wasm/target/wasm32-unknown-unknown/release/cobfront_web.wasm

rm -rf "$OUT"
mkdir -p "$OUT/data"
cp -R web/site/. "$OUT/"
rm -rf "$OUT/examples"
cp "$WASM" "$OUT/cobfront.wasm"

python3 - "$OUT" <<'PY'
import json, os, re, subprocess, sys, glob, datetime
out = sys.argv[1]

def read(p):
    with open(p, encoding="utf-8", errors="replace") as f:
        return f.read()

def books_in(d, base=""):
    """Copybooks under d, keyed by their path relative to the program's directory."""
    books = {}
    for root, _, files in os.walk(d):
        for f in sorted(files):
            if f.lower().endswith((".cpy", ".copy")):
                rel = os.path.relpath(os.path.join(root, f), d)
                books[rel] = read(os.path.join(root, f))
    return books

examples = []
hand = "web/site/examples"
hand_books = books_in(hand)
for p in sorted(glob.glob(f"{hand}/*.cbl")):
    stem = os.path.basename(p)[:-4]
    src = read(p)
    # only the copybooks this example names, so the tabs stay relevant
    books = {k: v for k, v in hand_books.items()
             if re.search(r"\bCOPY\s+\"?" + re.escape(k.rsplit(".", 1)[0]) + r"\b", src, re.I)}
    title = re.sub(r"^\d+-", "", stem).replace("-", " ")
    examples.append({"id": stem, "title": title, "path": f"{stem}.cbl",
                     "source": src, "copybooks": books, "from": f"web/site/examples/{stem}.cbl",
                     "cobc_output": read(p[:-4] + ".out") if os.path.exists(p[:-4] + ".out") else None})

titles = {"statements": "most statements", "files": "file I/O", "legacy": "legacy fixed format",
          "pp1": "COPY/REPLACE torture 1", "pp2": "COPY/REPLACE torture 2"}
for d in ("tests/programs", "tests/pp"):
    books = books_in(d)
    for p in sorted(glob.glob(f"{d}/*.cbl")):
        stem = os.path.basename(p)[:-4]
        expected = p[:-4] + ".out"
        examples.append({"id": f"test-{stem}", "title": "test: " + titles.get(stem, stem),
                         "path": os.path.basename(p), "source": read(p),
                         "copybooks": books if d == "tests/pp" else {}, "from": p,
                         "cobc_output": read(expected) if os.path.exists(expected) else None})

with open(os.path.join(out, "data", "examples.json"), "w") as f:
    json.dump(examples, f)

def git(*a):
    try:
        return subprocess.check_output(["git", *a], text=True).strip()
    except Exception:
        return ""

version = re.search(r'^version\s*=\s*"([^"]+)"', read("Cargo.toml"), re.M).group(1)
src_lines = sum(read(p).count("\n") for p in glob.glob("src/*.rs"))
site = {
    "version": version,
    "commit": git("rev-parse", "HEAD"),
    "commit_date": git("log", "-1", "--format=%cs"),
    "built": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d"),
    "wasm_bytes": os.path.getsize(os.path.join(out, "cobfront.wasm")),
    "src_lines": src_lines,
    "src_files": len(glob.glob("src/*.rs")),
    "examples": len(examples),
}
with open(os.path.join(out, "data", "site.json"), "w") as f:
    json.dump(site, f, indent=1)
print(f"site: {out} ({len(examples)} examples, {site['wasm_bytes']} bytes of wasm)")
PY
