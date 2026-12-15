#!/bin/bash
# Differential test of the parser against GnuCOBOL: for each program, compile
# and run the original with cobc, and the program cobfront prints back from
# its AST; the output and exit code must be the same. Also checks that
# printing is a fixpoint.
#
#   tools/roundtrip.sh [-I DIR]... FILE...
#
# One line per file: SAME, DIFF, NONDET (the original differs from itself),
# TIMEOUT (the original loops), ORIGFAIL (cobc rejects the original),
# PARSEFAIL, PRINTFAIL (cobc rejects the printed program), FIXPOINT.
# Exit status 1 if any file is DIFF, PARSEFAIL, PRINTFAIL or FIXPOINT.
here=$(cd "$(dirname "$0")/.." && pwd)
CF=${CF:-$here/target/release/cobfront}
incs=()
while [ "$1" = -I ]; do incs+=(-I "$(realpath "$2")"); shift 2; done
bad=0
for f in "$@"; do
  f=$(realpath "$f"); d=$(dirname "$f")
  w=$(mktemp -d)
  inc=(-I "$d" "${incs[@]}")
  if ! (cd "$w" && timeout 120 cobc -x "${inc[@]}" -o orig "$f" >/dev/null 2>&1); then
    if ! (cd "$w" && timeout 120 cobc -x -free "${inc[@]}" -o orig "$f" >/dev/null 2>&1); then
      echo "ORIGFAIL $f"; rm -rf "$w"; continue
    fi
  fi
  if ! "$CF" print "${inc[@]}" "$f" > "$w/p1.cob" 2> "$w/perr"; then
    echo "PARSEFAIL $f"; head -3 "$w/perr" | sed 's/^/    /'; bad=1; rm -rf "$w"; continue
  fi
  if ! (cd "$w" && timeout 120 cobc -x -o printed p1.cob > cerr 2>&1); then
    echo "PRINTFAIL $f"; grep -v FORTIFY "$w/cerr" | grep -v 'note:' | head -3 | sed 's/^/    /'; bad=1; rm -rf "$w"; continue
  fi
  "$CF" print "$w/p1.cob" > "$w/p2.cob" 2>/dev/null
  mkdir "$w/r1" "$w/r2" "$w/r3"
  run() { (cd "$w/$1" && timeout 10 "../$2" > ../"$3" 2>&1 < /dev/null; echo "rc=$?" >> ../"$3"); }
  run r1 orig o1; run r2 printed o2
  if grep -q '^rc=124$' "$w/o1"; then echo "TIMEOUT $f"
  elif cmp -s "$w/o1" "$w/o2"; then
    if cmp -s "$w/p1.cob" "$w/p2.cob"; then echo "SAME $f"; else echo "FIXPOINT $f"; bad=1; fi
  else
    run r3 orig o3
    if ! cmp -s "$w/o1" "$w/o3"; then echo "NONDET $f"
    else echo "DIFF $f"; diff "$w/o1" "$w/o2" | head -5 | sed 's/^/    /'; bad=1; fi
  fi
  rm -rf "$w"
done
exit $bad
