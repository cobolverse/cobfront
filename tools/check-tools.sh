#!/bin/bash
# Every program in ferrobol and cobol2rust parses with that tool's extensions
# (cobfront --ext ferrobol / --ext cobol2rust), apart from the few that are
# meant to fail.
#
#   tools/check-tools.sh FERROBOL_DIR COBOL2RUST_DIR
here=$(cd "$(dirname "$0")/.." && pwd)
CF=${CF:-$here/target/release/cobfront}
ferrobol=$1 cobol2rust=$2
# expected failures: a missing copybook, a deliberately bad line, a copybook
# that isn't a program, and THREAD-LOCAL-STORAGE (both tools reject it)
expect_fail='neg/copymiss.cbl|scripts/badline.cbl|copy/CUSTREC.cbl|audit/P-NEW-1.cbl'
bad=0 n=0
check() { # dir ext
  while read -r f; do
    n=$((n + 1))
    d=$(dirname "$f")
    if out=$("$CF" check --ext "$2" -I "$d" -I "$d/copy" "$f" 2>&1); then
      if [[ $f =~ $expect_fail ]]; then echo "UNEXPECTED-PASS $f"; bad=1; fi
    elif ! [[ $f =~ $expect_fail ]]; then
      echo "FAIL $f"; echo "$out" | head -3 | sed 's/^/    /'; bad=1
    fi
  done < <(find "$1" -name '*.cbl' -not -path '*/target/*' | sort)
}
check "$ferrobol" ferrobol
check "$cobol2rust" cobol2rust
echo "$n programs checked"
exit $bad
