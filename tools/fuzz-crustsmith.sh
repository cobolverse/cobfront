#!/bin/bash
# Round-trip N crustsmith programs (https://github.com/cobolverse/crustsmith):
#   tools/fuzz-crustsmith.sh CRUSTSMITH_BINARY [N] [SEED] [extra crustsmith flags...]
here=$(cd "$(dirname "$0")/.." && pwd)
cs=$1; n=${2:-100}; seed=${3:-$RANDOM}; shift 3 2>/dev/null
out=$(mktemp -d)
"$cs" --seed "$seed" --programs "$n" --statements 80 --outdir "$out" "$@" > /dev/null
"$here/tools/roundtrip.sh" "$out"/*.cbl | tee "$out/results.txt" | grep -v '^SAME'
echo "seed $seed: $(grep -c '^SAME' "$out/results.txt")/$n SAME; programs kept in $out"
