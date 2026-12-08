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

### 1. Generate Android Upload Keystore

Run locally and keep `upload-keystore.jks` secure — **never commit it**.

```bash
keytool -genkeypair -v \
  -keystore upload-keystore.jks \
  -alias upload \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -dname "CN=CleanScope, O=CleanScope, C=FI"

# Encode for GitHub secret
base64 -i upload-keystore.jks | pbcopy   # macOS — copies to clipboard
```

Store `upload-keystore.jks` in a secure location (password manager or encrypted backup). If lost, you cannot update the app on Play Store.

### 2. Google Play Console Setup

1. Create a [Google Play Developer account](https://play.google.com/console) ($25 one-time fee) if not already done.
2. Create the app with package name `com.cleanscope.app`.
3. **Upload the first AAB manually** — the Play Store API can only update existing apps, not create new ones.

Build and upload the first AAB locally:

```bash
# Create a keystore.properties at src-tauri/gen/android/keystore.properties
cat > src-tauri/gen/android/keystore.properties << EOF
keyAlias=upload
password=<your-keystore-password>
storeFile=/absolute/path/to/upload-keystore.jks
EOF

# Build the AAB
npm run tauri android build -- --aab

# The AAB is at:
# src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab
```

Upload this AAB through Play Console → Testing → Internal testing → Create new release.

### 3. Google Cloud Service Account

1. Go to [Google Cloud Console](https://console.cloud.google.com) → IAM & Admin → Service Accounts.
2. Create a service account (e.g., `github-play-deploy`).
3. Create a JSON key for the service account and download it.
4. In Play Console: Setup → API access → link to your Google Cloud project.
5. In Play Console: Users and permissions → Invite new users → enter the service account email → grant, for CleanScope: **View app information**, **Release apps to testing tracks** and **Manage store presence** (listing sync). Verify with `just play-status` — a 403 means this step is missing.

### 4. GitHub Secrets

In the repository Settings → Secrets and variables → Actions, add:

| Secret | Value |
|--------|-------|
| `ANDROID_KEY_BASE64` | Output of `base64 -i upload-keystore.jks` |
| `ANDROID_KEY_ALIAS` | `upload` |
| `ANDROID_KEY_PASSWORD` | Password chosen during keytool |
| `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` | Full contents of the service account JSON key file |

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

- **16 KB page alignment**: Google Play requires 16 KB page-size support for apps targeting Android 15+ ([Android docs](https://developer.android.com/guide/practices/page-sizes)). CI builds with NDK r28c, which links 16 KB-aligned by default, and `src-tauri/build.rs` passes `-z max-page-size=16384` for the Android library so a local build with an older NDK is aligned too. The Android build jobs fail if any packaged `.so` has a LOAD segment aligned below 16384 (`scripts/check-elf-alignment.sh`; locally `just android-check-alignment <aab|apk>`).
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
