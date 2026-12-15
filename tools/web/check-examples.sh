#!/bin/sh
# The site's hand-written examples are real programs: each NAME.cbl with a NAME.out
# must compile with GnuCOBOL and print exactly NAME.out (the playground shows it).
set -eu
cd "$(dirname "$0")/../../web/site/examples"
ex=$(pwd); bad=0
for out in *.out; do
  n=${out%.out}; w=$(mktemp -d)
  if (cd "$w" && cobc -x -I "$ex" -o prog "$ex/$n.cbl" >/dev/null 2>&1 && ./prog > got < /dev/null) \
     && cmp -s "$w/got" "$out"; then echo "ok   $n"
  else echo "FAIL $n"; bad=1; fi
  rm -rf "$w"
done
exit $bad
