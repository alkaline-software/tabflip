# Release

How a release of Tabflip is cut, command by command: the version, the changelog, the checks before the tag, the tag, signing and notarizing the Mac images, publishing, installing, cleaning up, and redoing a release. Tabflip is a Mac's alone, so a release is two disk images and nothing else. Each guard below is there because a release went wrong without it; "When something fails" says which.

## What a release is

A `v*` tag names the commit, and everything on the release is built, tested and published from the signer's Mac. Nothing waits for GitHub's runners, which are many times slower (a Mac runner has 3 cores and 7 GB). Tabflip is published for the Mac alone: `scripts/release-publish.sh` makes the GitHub Release as a draft, with the tag's section of `CHANGELOG.md` as its notes, attaches the two disk images under stable names and publishes it:

| asset | built by | signed |
|---|---|---|
| `tabflip-mac-arm64.dmg` | the signer's Mac | Developer ID, notarized, stapled |
| `tabflip-mac-x64.dmg` | the signer's Mac | Developer ID, notarized, stapled |

The names never change, so `releases/latest/download/<name>` stays valid, and the app fetches its own update from it. `release.yml` runs only by hand (`gh workflow run release --ref vX.Y.Z`) and builds ad-hoc signed images on GitHub into a draft. A release is not done until step 6 has published the draft: `releases/latest`, which the app's update check follows, names only published releases.

**Who does what.** Anyone with write access does steps 1 to 4. Steps 5 and 6 need the Developer ID certificate and a notarytool profile, which the signer has (at present Pingfan). Nothing personal is in the repository: the scripts find the certificate in the keychain, or take `TABFLIP_SIGN_IDENTITY` and `TABFLIP_NOTARY_PROFILE`.

## One-time setup on a Mac

Everyone:

- Rust via rustup (`curl https://sh.rustup.rs | sh`).
- Xcode's command line tools (`xcode-select --install`).
- `gh auth login` with an account that has write access to the repository.

The signer, in addition:

- `rustup target add x86_64-apple-darwin`
- `cargo install cargo-packager --locked`
- The certificate `Developer ID Application: Pingfan Hu (XC2WL5WN7J)` in the login keychain (`security find-identity -v -p codesigning` lists it).
- The notarytool keychain profile `notarytool-profile` (`xcrun notarytool store-credentials notarytool-profile` once, with the Apple ID, an app-specific password and team `XC2WL5WN7J`).

For the disk image's background only: `uv` (which fetches Pillow itself) and the LXGW WenKai Medium font in `~/Library/Fonts`. The icon needs nothing beyond a Mac (`swift` ships with it).

A developer without a Developer ID can still keep Accessibility granted across dev builds: `scripts/make-dev-cert.sh` once (`docs/platform.md`, Dev builds and signing).

## Each release

### 1. Bump the version

The version lives in one file, the workspace's `Cargo.toml` (`version = "X.Y.Z"`); both crates inherit it. `Cargo.lock` records the crates' versions too, and a release is built with `--locked`, so refresh it after the bump and commit it with the rest:

```
cargo check -p tabflip-app
```

`release-check.sh` refuses a number that disagrees with `Cargo.toml`.

### 2. Write the changelog section

What is made and waits for this release is in the studio's list: `Rscript scripts/records.R todo tabflip`, run in `standards`, its rows marked `release`.

Add `## vX.Y.Z` to `CHANGELOG.md`, newest first, written for the person installing the app: what changed for them, not which files moved. A numbered list, a topic in bold and then one sentence, small fixes gathered under **Fixes**, ten items at most. `release-check.sh` refuses a version with no section, and `scripts/release-notes.sh X.Y.Z` prints what the release page will show.

When a dependency, a face or a set of icons came or went since the last release, `Rscript scripts/licenses.R` writes the notices again (`crates/tabflip-app/assets/licenses.txt`); step 3 stops where they are behind.

### 3. Keep the display on, and check it before the tag

Commit the bump and the changelog, keep the Mac's display on until step 5 is done, then:

```
scripts/release-check.sh X.Y.Z
```

It holds the commit to everything the tag will be held to: the version in `Cargo.toml`, a changelog section, a notary service that answers to the saved credential (step 5 needs it, half an hour later), a lock that builds with `--locked`, a clean tree, no tag of that name yet, the core's tests, the app's tests (the languages' table), and the app build. Do not tag until it says "ready to tag". A tag redone means the Mac images built and notarized again.

### 4. Push and tag

```
git push origin HEAD                 # the branch
git push origin HEAD:main            # main, fast-forwarded to it
git tag -a vX.Y.Z -m "Tabflip vX.Y.Z"
git push origin refs/tags/vX.Y.Z
```

The tests that count are the ones step 3 ran on this commit: `release-publish.sh` refuses a tag on any other.

### 5. Build, sign and notarize the Mac images

From the tagged commit, both chips in one build: the last step of each runs on one core, so the two take the time of one. `release-publish.sh` refuses an image older than the tag's commit. The script packages the bundle with cargo-packager, signs it with the Developer ID and the hardened runtime, lays the disk image out through Finder over `scripts/dmg/background.png`, compresses it, signs it, submits it to the notary service, waits, staples and validates.

```
cargo build --release --locked -p tabflip-app --target aarch64-apple-darwin --target x86_64-apple-darwin
scripts/release-mac.sh --no-build --notarize --target aarch64-apple-darwin
scripts/release-mac.sh --no-build --notarize --target x86_64-apple-darwin
```

Each run ends with `built dist/tabflip-mac-<arch>.dmg (X.Y.Z, <arch>, signed, notarized)`. Check each run's exit code and last line, not output piped through `tail`.

### 6. Put them on the release and publish it

```
scripts/release-publish.sh X.Y.Z
```

It refuses unless `release-check.sh` passed on the tag's commit and both images are notarized, stapled and newer than that commit; then it uploads them to a draft, holds each to the checksum GitHub has for it, and publishes the draft as the latest release. A draft is not out: `releases/latest`, which the app's update check follows, names only published releases. The release is not done until it prints "published with notarized Mac images".

### 7. Install the release build, where Tabflip is kept

This step is for a Mac whose person uses Tabflip: `/Applications/Tabflip.app` is there already, or they ask for it. On any other it is passed over, since an installed Tabflip takes ⌘Tab from a person who did not ask for that. Step 8 does without it.

```
scripts/release-install.sh X.Y.Z
```

It puts the new bundle beside the old and in its place by a rename, never copied over it, since the installed app may be running and a copy over a running app's executable can end it. While the old one runs its files are kept, in `~/Library/Caches/Tabflip-replaced.noindex`, until the next install: with them deleted the system refuses every question about its windows, and nothing can move or read them (Mado, December 30, 2026).

Tabflip opens with no window and no Dock icon, only its item in the menu bar, and takes ⌘Tab as soon as Accessibility is given. The release build has its own entry in Privacy & Security ("Tabflip"), apart from the dev build's ("Tabflip dev"), so its first launch opens Settings on General, where Allow is. A later release, signed with the same Developer ID, keeps the grant. Two copies never run at once (`docs/platform.md`, One Tabflip at a time): `scripts/dev-app.sh` quits an installed copy before opening the build, and step 8 hands back.

### 8. Delete the compiled files

Every release has this step, without being asked, once the release is confirmed done: step 6 printed "published with notarized Mac images" and the installed copy, where there is one, opens. Nothing compiled is kept between releases; disk space is worth more than the minutes the next build takes.

```
scripts/release-clean.sh
```

- It runs `cargo clean`, which deletes `target/`: every build made while developing and for the release (debug, release, the Intel target), and with it the dev build's bundle.
- It deletes `dist/`, the two disk images, which are on the release by now.
- It empties the virtual machines (`scripts/vm-clean.R`).
- It asks Spotlight for every `Tabflip.app` and fails if there is one other than `/Applications/Tabflip.app`.
- If the dev build was running it quits it, since it has no files left, and opens `/Applications/Tabflip.app` in its place, where it is installed.

It refuses in two cases: there is an installed copy and it is not a notarized release, or `dist/` holds images of a version that is not published (a redo of the release wants them).

`vm-clean.R` empties VMPal's `Windows 11` and `Ubuntu 26`, whichever product left things there: the installers tried, the builds, the trash, the system's old updates and restore points, the machines' snapshots. The freed room goes back to the Mac. The system, the installed app and the build tools stay. A machine that has not run since it was last emptied is passed over, and one with another release's build in it is left to that release. Each is started, emptied and shut down in under a minute, or some minutes after Windows has updated itself, so `release-clean.sh` runs in the background.

Then what waited for the release is marked as out, in `standards`: `Rscript scripts/records.R todo --shipped tabflip`.

### 9. Go back to main

What was written after the tag (a lesson of this release, a document) is committed first, so `git status --short` prints nothing. Then:

```
branch=$(git branch --show-current)
git push origin HEAD
git switch main
git pull --ff-only
git merge "$branch"
git push origin main
```

`git status -sb` says `## main...origin/main` and nothing else. The next piece of work begins from there (`AGENTS.md`, Beginning and ending a piece of work).

## Redoing a release under the same tag

Delete the release and the tag on both sides, cancel a run still going (`gh run cancel <run-id>`), then repeat from step 3 with the new commit:

```
gh release delete vX.Y.Z --yes --repo alkaline-software/tabflip
git tag -d vX.Y.Z
git push origin :refs/tags/vX.Y.Z
git tag -a vX.Y.Z -m "Tabflip vX.Y.Z"
git push origin refs/tags/vX.Y.Z
```

The Mac images are built again from the new commit (step 5) and published again (step 6). A draft that will not be published is deleted (`gh release delete vX.Y.Z --yes`): the public never sees a draft, but it stands over the published releases in the maintainers' view.

## What stays fixed

- **The bundle identifier** `com.alkalinesoftware.tabflip` (`crates/tabflip-app/Cargo.toml`): a change makes macOS treat Tabflip as a new app, and everyone must allow Accessibility again.
- **The names machines know, in lower case**: the repository, the release's asset names (`tabflip-mac-arm64.dmg`, which every copy out there fetches its update by), the settings folder, `TABFLIP_*`, the crates and the binary. The app's name is Tabflip, with a capital, everywhere a person reads it: the bundle (`Tabflip.app`), its menus, the disk image. It was tabflip until v0.2.4. A copy from before looks for `tabflip.app` in the image it updates from, so the image is a case-insensitive HFS+ volume (`release-mac.sh`), and that copy keeps its lowercase folder until its next update, which takes the new name (`update::placed_as`).

## The pieces a release carries

- **The icon.** `scripts/icon/icon.html` is the drawing and `scripts/make-icon.sh` renders it into `crates/tabflip-app/assets/` (`docs/design.md`, The app icon). Change the drawing, run the script, rebuild, commit the assets.
- **The disk image's background.** `scripts/dmg/background.png`, drawn by `scripts/dmg/background.py` (Pillow, LXGW WenKai Medium) on the window's page color with the sapphire: "Drag Tabflip to Applications" and an arrow, 1320 by 840 at 2x for the 660 by 420 Finder window. Run the script only when the picture changes (`uv run --with pillow python3 scripts/dmg/background.py`); the PNG is committed.
- **The layout.** `release-mac.sh` mounts a read-write image and has Finder set the window, the 128 pt icons at 165 and 495, and the background, then converts it to a compressed read-only image. Only Finder writes a `.DS_Store` Finder honors, so the layout is not generated offline. This works on the GitHub macOS runners too.
- **The update inside the app.** About in Settings fetches the newer version's image from the release's stable asset name (`update::download`), mounts it, copies `Tabflip.app` beside the running bundle and swaps it in (`update::install`), then quits; the new app opens once the old process has ended. `tabflip --try-update <bundle>` does the same to a throwaway copy of the bundle and opens nothing, to try the steps short of the relaunch.

## When something fails

Every failure met while cutting a release gets a line here once it is solved, with what would have caught it, and the steps above are changed so it is caught before the tag next time.

- **"API rate limit exceeded" from `gh`** (Emaki v0.7.0 and Kotoba v0.2.0, released together): GitHub allows an account 5,000 requests an hour, shared by every tool signed in to it (`gh`, each agent's session, GitHub Desktop), and `gh run watch` asks every 3 seconds unless told otherwise, several requests each time, so two releases watched at once spent the hour and publishing was refused until it reset. Step 4 watches once a minute (`--interval 60`); keep to one watcher a run, and a loop of your own that asks GitHub waits a minute between asks too. `gh api rate_limit` says what is left and does not count against it.
- **`release-mac.sh` stops with "Finder ... AppleEvent timed out (-1712)"**: macOS asked whether the terminal may control Finder and nobody answered. Allow it (System Settings, Privacy & Security, Automation) and run the script again. Check the script's exit code and that both images are in `dist/`.
- **"No Keychain password item found for profile: notarytool-profile"** while the profile is in place: the Mac's screen is locked. The notary profile is in a keychain that opens only while the screen is unlocked, and a Mac that locks when the display sleeps loses it, in an agent's session or anyone's, while builds go on. Keep the display on (step 3) and notarize while the person is at the Mac; `release-check.sh` asks the notary service before anything is built.
- **`git push origin vX.Y.Z` stops with "src refspec vX.Y.Z matches more than one"**: a branch has the tag's name. Push the tag by its full name, `git push origin refs/tags/vX.Y.Z`, as step 4 does, and name a release's branch apart from its tag.
- **"Cargo.toml says X but the tag is vY"**: the version and the tag disagree. Fix `Cargo.toml`, commit, redo the tag.
- **"CHANGELOG.md has no section '## vX.Y.Z'"**: add it, commit, redo the tag.
- **`--locked` fails after a bump**: `Cargo.lock` was not refreshed. `cargo check -p tabflip-app`, commit the lock.
- **Notarization rejected**: `xcrun notarytool log <submission-id> --keychain-profile notarytool-profile`. The usual causes are a binary signed without `--options runtime` or an unsigned helper inside the bundle; the script signs with `--deep` and the hardened runtime, so look for a new binary the packager added.
- **Two Tabflips in Launchpad or Spotlight**: a second bundle on the disk. `mdfind "kMDItemFSName == 'tabflip.app'c"` (the `c` matches without case: an older copy is `tabflip.app`) lists them; keep only `/Applications/Tabflip.app`. The dev build's bundle is made in `target/debug/dev.noindex/`, which Spotlight passes by, and step 8 removes it with the rest of `target/`.
- **The Mac images on the release are ad-hoc signed**, or macOS says the app "cannot be opened" after an update: step 6 was skipped. Run `scripts/release-publish.sh X.Y.Z`. To check an installed copy: `spctl -a -vv /Applications/Tabflip.app` must say "Notarized Developer ID"; "rejected" with `Signature=adhoc` from `codesign -dv` is an image GitHub built. Reinstall from `dist/` (step 7).
- **The app's update check finds nothing after a release**: the release is still a draft. `releases/latest` names only published releases; run step 6.
- **Tags published as drafts and never published** (v0.1.0 to v0.1.3, before there was a Developer ID): their drafts held only CI's ad-hoc images and were deleted; the tags and the changelog sections stay.
- **"Node.js NN is deprecated" on a run**: an action is a major version behind. `gh api repos/<owner>/<action>/releases/latest -q .tag_name` gives the current one; move `rust.yml` and `release.yml` together.
