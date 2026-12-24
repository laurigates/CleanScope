# CleanScope

Privacy-respecting USB endoscope viewer for Android. No cloud, no telemetry, no complex Java/Kotlin — just pure Rust and Svelte running locally on your device.

CleanScope lets you view video feeds from USB-C endoscopes (UVC devices) on Android, with full control over your data and complete transparency over what the app does with your camera.

## Features

- **Privacy-First Design** - All video processing happens locally on your device. No cloud uploads, no telemetry, no data collection.
- **USB-C Endoscope Support** - Works with any standard UVC (USB Video Class) endoscope via USB-C.
- **Auto-Launch on Connection** - App automatically launches when you plug in an endoscope. Permission is auto-granted via device filter.
- **Format Flexibility** - Supports both MJPEG (compressed) and YUY2/YUYV (uncompressed) video formats. Toggle between formats and resolutions via the UI.
- **Save Photo** - Save the current picture as a JPEG to `Pictures/CleanScope`, where Google Photos and other gallery apps pick it up. Stays on the device.
- **Frame Validation** - Built-in corruption detection helps debug camera issues (adjustable sensitivity via environment variables).
- **ADB over WiFi Support** - Stream and control the app over WiFi while the USB-C port remains free for the endoscope.

## Tech Stack

| Category | Technology |
|----------|-----------|
| Runtime | Rust + Tauri v2 (Android) |
| Frontend | Svelte 5 with runes syntax |
| Language | TypeScript, Rust |
| USB Handling | Custom UVC negotiation + isochronous transfers via Android JNI |
| Video Processing | YUV→RGB conversion, frame assembly, validation |
| CI/CD | GitHub Actions (Rust tests, lint, typecheck, E2E tests) |

## Prerequisites

Before you can build and run CleanScope:

- **Rust** - Install [rustup](https://rustup.rs/); it installs the version pinned in `rust-toolchain.toml`, which CI uses too. To move to a newer Rust, change `channel` in that file (Renovate's `rust-toolchain` manager proposes the bump) and fix any new clippy lints in the same PR.
- **Rust Android targets** - Run `rustup target add aarch64-linux-android`
- **Android SDK** - API level 34 or higher
- **Android NDK** - Version 26+ (set `NDK_HOME` environment variable)
- **Node.js** - Version 20+
- **ADB** - Android Debug Bridge (comes with SDK platform-tools)
- **Tauri CLI** - Installed via npm

**Quick setup (macOS):**
```bash
# Install prerequisites using the justfile
just setup

# Verify everything is installed
just check-prereqs
```

## Getting Started

### Installation

```bash
# Clone the repository
git clone https://github.com/laurigates/CleanScope.git
cd CleanScope

# Install npm dependencies
just install

# Verify prerequisites
just check-prereqs
```

### Desktop Development

Desktop builds compile but USB functionality is stubbed (Android-only). Useful for testing UI changes:

```bash
# Start desktop development server
just dev
```

### Android Development

#### Physical Device

```bash
# Connect phone via USB and build/deploy
just android-dev

# Or: build standalone APK
just android-build
```

#### Emulator

Note: USB OTG is not supported in emulators. Use a physical device for endoscope testing.

```bash
# One-time setup
just setup-emulator
just emulator-create

# In terminal 1: start emulator (keep running)
just emulator-run

# In terminal 2: deploy app
just android-dev
```

## Development Commands

Run `just --list` to see all recipes. Key commands:

```bash
# Building & Deployment
just dev                 # Desktop development
just android-dev        # Build and deploy to Android device
just android-build      # Build Android APK
just wifi-deploy        # Build and deploy over WiFi

# Testing & Quality
just check-all          # Run all checks (lint, format, typecheck, rust)
just lint               # Check code style and formatting (Biome)
just lint-fix           # Fix style issues
just typecheck          # TypeScript/Svelte type check
just test               # Rust unit tests
just test-e2e           # Playwright E2E tests
just rust-check         # Rust cargo check
just rust-clippy        # Rust linter

# Debugging
just logs               # Stream app logs from device
just usb-debug          # Show connected USB devices and logs
just force-stop         # Stop the running app
just launch             # Launch app without rebuilding
```

## Documentation

| Page | Covers |
|---|---|
| [Architecture](docs/architecture.md) | components, Android USB flow and the video pipeline |
| [Development](docs/development.md) | testing with an endoscope over WiFi ADB, test suites, and environment variables |

## License

This project is licensed under the [MIT License](LICENSE).

## Learn More

- **Development Setup**: See [`CLAUDE.md`](CLAUDE.md) for detailed development workflow, conventions, and debugging tips.
- **Architecture**: See [`docs/blueprint/`](docs/blueprint/) for feature tracking, work orders, and architectural decisions.
- **Video Processing**: See [`docs/VIDEO_PIPELINE.md`](docs/VIDEO_PIPELINE.md) for frame assembly, format negotiation, and troubleshooting.
