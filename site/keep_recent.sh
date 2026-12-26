#!/usr/bin/env bash
# Adds the files of the last few versions of the site to site/_site/, next to the current ones.
#
#     bash site/keep_recent.sh            # after make_site.py, needs the full git history
#     bash site/keep_recent.sh <folder>   # also keeps every version there, so the next run does not build it again
#
# File names change with their content, and a phone or the CDN can hold on to an older page for about ten minutes.
# That older page still asks for the older names, so they have to exist or it shows up without styles.
# The old versions are rebuilt from git. Nothing in the current build is overwritten.
set -euo pipefail
cd "$(dirname "$0")/.."
old="$(mktemp -d)"
trap 'rm -rf "$old"; git worktree prune' EXIT
kept="${1:-$old/kept}"
mkdir -p "$kept"

now="$(git rev-parse HEAD)"
# The current site is an old version for the next run. Its pictures and the deck keep their names, so they don't need keeping.
tar -C site/_site --exclude=./previews --exclude=./download -c . | gzip -1 > "$old/now.tgz"

commits="$(git log -n 6 --first-parent --format=%H -- site words lib templates/style.css media changelog.yaml)"
for commit in $commits; do
  if [[ "$commit" == "$now" || -s "$kept/$commit.tgz" ]]; then continue; fi
  git worktree add --quiet --detach "$old/$commit" "$commit"
  {
    python "$old/$commit/site/make_site.py" --out "$old/$commit/out" > /dev/null
    tar -C "$old/$commit/out" -c . | gzip -1 > "$old/$commit.tgz"
    mv "$old/$commit.tgz" "$kept/"  # whole or not at all
  } &  # all at once, to keep the deploy quick
  pids="${pids:-} $commit:$!"
done
for build in ${pids:-}; do
  wait "${build#*:}" || echo "Skipped ${build%%:*}: its site does not build."
done
for commit in $commits; do  # newest first, so the newest copy of a file wins
  if [[ -s "$kept/$commit.tgz" ]]; then tar -C site/_site -xzf "$kept/$commit.tgz" --skip-old-files; fi
done
for file in "$kept"/*.tgz; do  # only what the next run can need
  if [[ -e "$file" && "$commits" != *"$(basename "$file" .tgz)"* ]]; then rm "$file"; fi
done
mv "$old/now.tgz" "$kept/$now.tgz"
echo "site/_site: $(find site/_site -type f | wc -l) files with the recent versions kept, $(du -sh site/_site | cut -f1)"
