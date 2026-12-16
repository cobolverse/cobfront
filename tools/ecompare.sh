#!/bin/bash
# The preprocessor against GnuCOBOL's: cobfront's tokens after COPY and
# REPLACE must be the same text-words as `cobc -E` gives (comment entries
# aside: cobc drops AUTHOR. and friends entirely).
#
#   tools/ecompare.sh [-I DIR]... FILE...
here=$(cd "$(dirname "$0")/.." && pwd)
CF=${CF:-$here/target/release/cobfront}
incs=()
while [ "$1" = -I ]; do incs+=(-I "$(realpath "$2")"); shift 2; done
norm() { awk '{ if ($0 ~ /^[XxZzNn]?["'"'"']/) print; else print toupper($0) }' |
  awk 'skip && $0 == "." { skip = 0; next } { skip = 0 } /^(AUTHOR|INSTALLATION|DATE-WRITTEN|DATE-COMPILED|SECURITY|REMARKS)$/ { skip = 1; next } { print }'; }
bad=0
for f in "$@"; do
  f=$(realpath "$f"); d=$(dirname "$f"); w=$(mktemp -d)
  inc=(-I "$d" "${incs[@]}"); fmt=()
  if ! (cd "$w" && cobc -E "${inc[@]}" "$f" > e.i 2>/dev/null); then
    if (cd "$w" && cobc -free -E "${inc[@]}" "$f" > e.i 2>/dev/null); then fmt=(--free); else echo "ECFAIL $f"; rm -rf "$w"; continue; fi
  fi
  grep -v '^#' "$w/e.i" > "$w/e.cob"
  "$CF" tokens --free "$w/e.cob" 2>/dev/null | awk -F'\t' '$2 != "CommentEntry"' | cut -f3 | norm > "$w/a"
  "$CF" tokens "${fmt[@]}" "${inc[@]}" "$f" 2>/dev/null | awk -F'\t' '$2 != "CommentEntry"' | cut -f3 | norm > "$w/b"
  if cmp -s "$w/a" "$w/b"; then echo "SAME $f"; else echo "DIFF $f"; diff "$w/a" "$w/b" | head -6 | sed 's/^/    /'; bad=1; fi
  rm -rf "$w"
done
exit $bad
