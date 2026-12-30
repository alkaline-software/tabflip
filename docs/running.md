# Running it

The dev build, the relaunch after a change, and the clean-up after a release.

```
scripts/dev-app.sh              build, bundle, sign and open the dev app
target/debug/tabflip --list     the windows as the switcher sees them (needs Accessibility)
```

One dev build at a time: `scripts/dev-app.sh` quits a running copy, the installed one included, before it opens the build. The dev bundle is signed so Accessibility survives a rebuild (`docs/platform.md`, Dev builds and signing). A release ends with `scripts/release-clean.sh`, which deletes everything compiled and empties the virtual machines (`docs/release.md`, step 8).
