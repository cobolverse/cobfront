#!/usr/bin/env bash
# Moves this repository's cobfront pin to the newest commit on a cobfront branch
# and opens (or updates) one pull request with the change. action.yml runs it in
# the dependent repository's checkout; it also runs by hand there:
#
#   MANIFESTS="Cargo.toml" DRY_RUN=true path/to/bump.sh
#
# It handles both ways the tools depend on cobfront:
#   cobfront = { git = "...", rev = "<sha>" }   the rev moves, then the lock file
#   cobfront = { git = "..." }                  only the lock file moves
set -euo pipefail

manifests=${MANIFESTS:-Cargo.toml}
url=${COBFRONT_URL:-https://github.com/cobolverse/cobfront}
ref=${COBFRONT_REF:-main}
branch=${BUMP_BRANCH:-cobfront-bump}
check=${CHECK-cargo check --locked}
dry_run=${DRY_RUN:-false}

slug=${url#https://github.com/}
slug=${slug%.git}
short() { echo "${1:0:7}"; }
lock_of() {
  local root
  root=$(cargo metadata --format-version 1 --no-deps --manifest-path "$1" | jq -r .workspace_root)
  echo "$root/Cargo.lock"
}
# the cobfront commit a lock file holds now
locked_sha() {
  sed -n "s|^source = \"git+${url}[^#]*#\([0-9a-f]*\)\"\$|\1|p" "$1" | sort -u
}

target=$(git ls-remote "$url" "refs/heads/$ref" | cut -f1)
[ -n "$target" ] || { echo "::error::no branch $ref at $url"; exit 1; }
echo "cobfront $ref is at $target"

read -r -a list <<<"$(echo $manifests)"
first_lock=$(lock_of "${list[0]}")
old=$(locked_sha "$first_lock" | head -1)
[ -n "$old" ] || { echo "::error::${list[0]}'s lock file has no cobfront from $url"; exit 1; }

# 1. every rev = "..." on a line that names cobfront's repository
for m in "${list[@]}"; do
  sed -i -E "\|${url}| s/rev = \"[0-9a-f]+\"/rev = \"${target}\"/" "$m"
done
# 2. every lock file, in the order given (a path dependency's lock comes after it)
for m in "${list[@]}"; do
  cargo update --quiet -p cobfront --precise "$target" --manifest-path "$m"
  lock=$(lock_of "$m")
  now=$(locked_sha "$lock")
  if [ "$now" != "$target" ]; then
    echo "::error::$lock still holds cobfront ${now:-nothing} after the update; is its pin in a form this script doesn't edit?"
    exit 1
  fi
done

open_pr=""
if [ "$dry_run" != true ]; then
  open_pr=$(gh pr list --head "$branch" --state open --json number --jq '.[0].number // empty')
fi
if git diff --quiet; then
  echo "already on cobfront $(short "$target")"
  if [ -n "$open_pr" ]; then
    gh pr close "$open_pr" --delete-branch \
      --comment "The default branch already has cobfront $(short "$target"), so this bump isn't needed any more."
  fi
  exit 0
fi

# 3. does it still build?
checked=""
if [ -n "$check" ]; then
  checked="passed"
  for m in "${list[@]}"; do
    echo "::group::$check --manifest-path $m"
    if ! $check --manifest-path "$m"; then checked="failed (\`$check --manifest-path $m\`)"; fi
    echo "::endgroup::"
  done
fi

# 4. the commits it brings in
log=$(gh api "repos/$slug/compare/$old...$target" \
  --jq '.commits[] | "- [`\(.sha[0:7])`](\(.html_url)) \(.commit.message | split("\n")[0])"' 2>/dev/null || true)
count=$(printf '%s\n' "$log" | grep -c . || true)
title="Bump cobfront to $(short "$target")"
body=$(cat <<BODY
Moves cobfront from \`$(short "$old")\` to \`$(short "$target")\`, the head of its \`$ref\` branch: [$count commits]($url/compare/$old...$target).

$log
${checked:+
\`$check\`: **$checked**.
}
Opened by the \`cobfront-bump\` workflow, which runs [cobfront's bump action]($url/tree/main/.github/actions/bump-dependent). It updates this pull request as cobfront moves, and closes it once the default branch has caught up.
BODY
)

echo "$title"
echo "$body"
git --no-pager diff --stat
if [ "$dry_run" = true ]; then exit 0; fi

git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
base=$(git rev-parse --abbrev-ref HEAD)
git commit --quiet -am "$title" -m "$url/compare/$old...$target"
# push only when the branch's files differ, so a run with nothing new
# doesn't rewrite the pull request
if git fetch --quiet --depth=1 origin "refs/heads/$branch" 2>/dev/null &&
   git diff --quiet FETCH_HEAD HEAD; then
  echo "$branch already has this change"
else
  git push --quiet --force origin "HEAD:refs/heads/$branch"
fi
draft=()
case $checked in failed*) draft=(--draft) ;; esac
if [ -n "$open_pr" ]; then
  gh pr edit "$open_pr" --title "$title" --body "$body"
else
  gh pr create --base "$base" --head "$branch" --title "$title" --body "$body" "${draft[@]}"
fi
