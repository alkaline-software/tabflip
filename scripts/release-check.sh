#!/bin/zsh
# Everything a tag will be held to, checked here before it is pushed: the
# version in Cargo.toml and Cargo.lock, the changelog section, the notary
# credential, a clean tree, no tag of that name yet, the tests, and the
# build. A tag that fails is a tag redone, with the images built again.
#
#   scripts/release-check.sh 0.2.0
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
v="${1:?version, e.g. 0.2.0}"
fail() { print -u2 "release-check: $1"; exit 1; }

grep -q "^version = \"$v\"$" Cargo.toml || fail "Cargo.toml does not say version = \"$v\""
scripts/release-notes.sh "$v" > /dev/null || fail "CHANGELOG.md has no section for v$v"
# The notary service is asked now, with what release-mac.sh will use: a
# credential it cannot reach is found here, not after the tag is out.
said=$(xcrun notarytool history --keychain-profile "${TABFLIP_NOTARY_PROFILE:-notarytool-profile}" 2>&1) \
  || fail "the notary service cannot be reached with the saved credential (docs/release.md, When something fails):
${said##*Error: }"

# What is kept over time is in its columns (docs/docs.md of the standards, Records).
Rscript scripts/records.R --check || fail "a record is not as it should be (Rscript scripts/records.R --check)"

# It thanks those whose work the app is built on (docs/docs.md of the standards, The README).
grep -q "^## Acknowledgments" README.md || fail "README.md has no Acknowledgments"

# Everything linked in is named with its license in what the app shows.
Rscript scripts/licenses.R --check || fail "the notices are not up to date (Rscript scripts/licenses.R)"

# --locked, as the release is built: a lock that was not refreshed fails here.
cargo check --locked -p tabflip-app -p tabflip-core 2>&1 | tail -1
[[ -z "$(git status --porcelain)" ]] || fail "uncommitted changes; the tag would not hold them"
git rev-parse -q --verify "refs/tags/v$v" > /dev/null && fail "the tag v$v exists already (docs/release.md, redoing a release)"

# Every test there is: no other machine runs them after this.
# With a home of their own, so none can reach the person's.
export TABFLIP_HOME=$(mktemp -d) ALKALINE_YOU=$(mktemp -d)
said=$(cargo test --locked --workspace --no-fail-fast 2>&1) || { print -r -- "$said" | grep -E "^test .*FAILED|panicked|^error" | head -20; fail "the tests fail"; }
print -r -- "$said" | awk '/^test result/ { p += $4 } END { print p " tests passed" }'
cargo build --locked -p tabflip-app 2>&1 | tail -1
# release-publish.sh asks for this: the commit that passed.
mkdir -p target && git rev-parse HEAD > target/release-checked
print "release-check: v$v is ready to tag at $(git rev-parse --short HEAD)"
