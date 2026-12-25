# Publishing to Google Play Store

This document covers the one-time manual setup required before the automated GitOps pipeline can publish releases to Google Play.

## Overview

The pipeline works as follows:

```
git commit -m "feat: ..."
  → push to main
  → release-please.yml bumps versions and opens a PR
  → PR merged → GitHub release created
  → the same run calls android-bundle.yml: signed AAB + R8 mapping, uploaded to the
    track in play.toml with release notes rendered from that version's CHANGELOG entry
```

## Source of truth

Everything Play shows that has an API lives in this repository. The Play Console is
not edited by hand; a hand edit shows up as drift in the weekly status run and is
overwritten by the next push.

| Value | File | Pushed by |
|---|---|---|
| Package, release track and status, bundle/mapping paths | `play.toml` | `android-bundle.yml` |
| Default language, contact email/website/phone | `play.toml` `[details]` | `play-listing.yml` |
| Title, short and full description, video | `fastlane/metadata/android/<lang>/*.txt` | `play-listing.yml` |
| Icon, feature graphic, screenshots | `fastlane/metadata/android/<lang>/images/` | `play-listing.yml` |
| Release notes | `CHANGELOG.md` (release-please), rendered by `playctl whatsnew` | `android-bundle.yml` |
| Version name and code | `package.json` → `tauri.conf.json` (release-please) | the AAB |
| Java and Node versions | `.mise.toml` | `setup-tauri-android` action |

The tool is `playctl` from `android-play-plugin` in
[laurigates/claude-plugins](https://github.com/laurigates/claude-plugins); CI runs it
as the plugin's composite action, pinned by commit SHA, and locally `just play <cmd>`.
Category, tags, app content declarations and the closed-test tester count have no
API and stay console-only (`playctl status` lists them).

```bash
just play validate          # offline: limits, image sizes, required graphics
just play whatsnew          # release notes the next upload would carry
just play diff              # repo vs console, read-only
just play push --dry-run    # what a push would change
just play promote --from internal --to alpha
```

Version files updated automatically by release-please:
- `package.json` (primary)
- `src-tauri/tauri.conf.json`
- `src-tauri/Cargo.toml`

## Prerequisites (One-Time Setup)

The generic steps, with the command or Console page for each, are in the
android-play-plugin's
[docs/LIFECYCLE.md](https://github.com/laurigates/claude-plugins/blob/main/plugins/android-play-plugin/docs/LIFECYCLE.md).
`just play-doctor` checks every step that can be checked and lists the Console-only ones.

| Step | CleanScope value / command |
|---|---|
| App | `com.cleanscope.app`, en-GB |
| Upload key | `upload-keystore.jks`, alias `upload`. `just keystore generate\|secrets\|verify\|backup --to DIR`; password in Keychain service `cleanscope-upload-keystore` |
| Local release build | `just keystore-properties /abs/path/upload-keystore.jks`, then `npm run tauri android build -- --aab` |
| Service account | `github-play-deploy@cleanscope-play.iam.gserviceaccount.com` (shared with Catchpad), one key per repo. `just sa-key list\|rotate\|prune` |
| SA grants | `play.toml` `[[access]]`; `just play access` shows drift, `--apply` fixes it |
| Privacy policy | `docs/privacy-policy.html` → pages.yml → `play.toml` `[policy]` |

### GitHub Secrets

| Secret | Value | Set by |
|--------|-------|--------|
| `ANDROID_KEY_BASE64` | base64 of `upload-keystore.jks` | `just keystore secrets` |
| `ANDROID_KEY_ALIAS` | `upload` | `just keystore secrets` |
| `ANDROID_KEY_PASSWORD` | keystore password | `just keystore secrets` |
| `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` | service-account JSON key | `just sa-key rotate` (also sets variable `GOOGLE_PLAY_SA_KEY_ID`) |

## Workflow Files

| File | Purpose |
|------|---------|
| `.github/workflows/release-please.yml` | Runs on push to main; creates version bump PRs and GitHub releases, then calls `android-bundle.yml` when a release is created |
| `.github/workflows/android-bundle.yml` | Reusable: signed AAB, 16 KB alignment check, upload with mapping and notes via playctl |
| `.github/workflows/android-release.yml` | Manual `workflow_dispatch` rebuild/re-upload or build-only (first upload) |
| `.github/workflows/android-build.yml` | Debug APK on PRs that touch the Android build |
| `.github/actions/setup-tauri-android/` | Shared toolchain setup for the two builds |
| `.github/workflows/play-listing.yml` | PR: validate + dry-run plan; main: push listing, details and graphics |
| `.github/workflows/play-status.yml` | Weekly tracks, drift and policy-deadline report (see `docs/PLAY_STORE_STATUS.md`) |
| `play.toml` | Play configuration (see Source of truth) |
| `release-please-config.json` | release-please configuration |
| `.release-please-manifest.json` | Current version state tracked by release-please |

## Signing Configuration

`src-tauri/gen/android/app/build.gradle.kts` reads signing credentials from `src-tauri/gen/android/keystore.properties` at build time. This file is gitignored and must be created:

- **Locally**: Create manually for local release builds (see step 2 above).
- **CI**: Written by the `android-bundle.yml` build job from GitHub Secrets and removed after the build.

## Releasing

### Automated (normal flow)

1. Use conventional commits on the `main` branch:
   - `feat: ...` → minor version bump
   - `fix: ...` → patch version bump
   - `feat!: ...` or `BREAKING CHANGE:` → major version bump
2. release-please opens a PR when it detects releasable commits.
3. Review the PR (check version bump and CHANGELOG entries), then merge.
4. release-please creates a GitHub release; `android-bundle.yml`, called from the same run, builds and uploads it.
5. Check Play Console → Testing → Internal testing for the new release.

### Manual (workflow_dispatch)

Trigger `android-release.yml` manually (`gh workflow run android-release.yml`; track and status default to `play.toml`) to rerun a failed publish. Play rejects a versionCode it already has, so this cannot re-publish a version that went through.

### Promoting to Higher Tracks

The pipeline only uploads to the **internal** track. To promote:

`just play promote --from internal --to alpha` copies the latest internal release (with its notes) to closed testing. `--to production --rollout 0.1` starts a staged rollout. `--dry-run` shows the release first.

## Caveats

- **16 KB page alignment**: Google Play requires 16 KB page-size support for apps targeting Android 15+ ([Android docs](https://developer.android.com/guide/practices/page-sizes)). CI builds with NDK r28c, which links 16 KB-aligned by default, and `src-tauri/build.rs` passes `-z max-page-size=16384` for the Android library so a local build with an older NDK is aligned too. The Android build jobs fail if any packaged `.so` has a LOAD segment aligned below 16384 (`scripts/check-elf-alignment.sh`; locally `just android-check-alignment <aab|apk>`). The pull request build also runs `zipalign -c -P 16` on the debug APK, which checks that the libraries start on a 16 KB boundary inside the archive.
- **`build.gradle.kts` is not auto-regenerated**: Unlike `tauri.properties`, this file persists across `tauri android init` runs. Signing changes added here are safe.
- **First upload must be manual**: See step 2 above.

## Verification

After setup, verify the full pipeline:

1. Make a conventional commit and push to `main`.
2. Confirm release-please opens a PR that bumps all three version files.
3. Merge the PR; confirm a GitHub release is created.
4. Confirm the `Android bundle` jobs (build, publish) of that `release-please.yml` run succeed.
5. Check Play Console internal track for the new release.

Verify local signing:

```bash
jarsigner -verify \
  src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab
```
