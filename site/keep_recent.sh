#!/usr/bin/env bash
# Adds the files of the last few versions of the site to site/_site/, next to the current ones.
#
#     bash site/keep_recent.sh       # after make_site.py, needs the full git history
#
# File names change with their content, and a phone or the CDN can hold on to an older page for about ten minutes.
# That older page still asks for the older names, so they have to exist or it shows up without styles.
# The old versions are rebuilt from git. Nothing in the current build is overwritten.
set -euo pipefail
cd "$(dirname "$0")/.."
old="$(mktemp -d)"
trap 'rm -rf "$old"; git worktree prune' EXIT

commits="$(git log -n 6 --first-parent --format=%H -- site words lib templates/style.css media changelog.yaml)"
for commit in $commits; do
  git worktree add --quiet --detach "$old/$commit" "$commit"
  python "$old/$commit/site/make_site.py" --out "$old/$commit/out" > /dev/null &  # all at once, to keep the deploy quick
  pids="${pids:-} $commit:$!"
done
for build in $pids; do  # newest first, so the newest copy of a file wins
  if wait "${build#*:}"; then
    tar -C "$old/${build%%:*}/out" -c . | tar -C site/_site -x --skip-old-files
  else
    echo "Skipped ${build%%:*}: its site does not build."
  fi
done
echo "site/_site: $(find site/_site -type f | wc -l) files with the recent versions kept, $(du -sh site/_site | cut -f1)"
