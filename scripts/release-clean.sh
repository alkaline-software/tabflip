#!/bin/zsh
# The end of a release: delete everything compiled. target/ (every build
# made while developing and for the release) and dist/ (the two disk
# images, which are on the release by now), then look for a Tabflip.app
# other than the installed one. All of it is rebuilt from the source.
# The virtual machines on this Mac are emptied too (scripts/vm-clean.R).
#
# The dev build may be running. Its files go with target/ and it keeps
# running, since a running program holds what it has open; then it is
# quit and /Applications/Tabflip.app is opened in its place, so the
# installed copy must be a notarized release, or this refuses. A Mac
# need not have one (docs/release.md step 7): then nothing is opened.
#
#   scripts/release-clean.sh
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
root="$PWD"
fail() { print -u2 "release-clean: $1"; exit 1; }

# ps, not pgrep: pgrep leaves out its own ancestors.
running=$(ps -axo pid=,command= | awk -v t="$root/target/" 'index($0, t) && $2 != "awk"' || true)
app=/Applications/Tabflip.app
installed=""
if [[ -e "$app" ]]; then
  installed=1
  spctl -a -vv "$app" 2>&1 | grep -q "Notarized Developer ID" \
    || fail "$app is not a notarized release (docs/release.md step 7)"
fi

# Images still in dist/ are a release's. A release not yet published may
# be redone, and a redo wants them and the release builds.
if [[ -n "$(print -l dist/*.dmg(N))" ]]; then
  v=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
  draft=$(gh release view "v$v" --repo alkaline-software/tabflip --json isDraft -q .isDraft 2>/dev/null || true)
  [[ "$draft" == false ]] || fail "dist/ holds disk images and v$v is not published (docs/release.md step 6)"
fi

before=$(du -sh . | cut -f1)
cargo clean
rm -rf dist
print "release-clean: $before before, $(du -sh . | cut -f1) now"

# What releases left in the virtual machines, given back to this Mac's
# disk. A machine that could not be emptied is said at the end, with the
# rest done.
machines=ok
Rscript scripts/vm-clean.R || machines=left

# Spotlight's names are matched without case ('…'c): an older bundle is tabflip.app.
others=$(mdfind "kMDItemFSName == 'tabflip.app'c" | grep -vix "$app" || true)
[[ -z "$others" ]] || fail "another Tabflip.app is on the disk; Launchpad and Spotlight list each one:
$others"
if [[ -n "$installed" ]]; then
  print "release-clean: only $app is left"
else
  print "release-clean: no Tabflip.app is on this Mac"
fi
if [[ -n "$running" ]]; then
  pkill -TERM -f "$root/target/" || true
  if [[ -n "$installed" ]]; then
    print "release-clean: the build that was running has no files left; the installed one takes over"
    sleep 1
    open "$app"
  else
    print "release-clean: the build that was running has no files left, and was quit"
  fi
fi
[[ "$machines" == ok ]] || fail "a virtual machine was not emptied (above); run Rscript scripts/vm-clean.R again"
