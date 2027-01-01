# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

CleanScope is a privacy-respecting Android application for viewing video feeds from USB-C endoscopes (UVC devices). Built with Tauri v2 + Rust to avoid Java/Kotlin complexity.

Phase and feature status: `docs/blueprint/feature-tracker.json`.

## Development Commands

Run `just --list` for all available recipes. Key commands:

```bash
# Install dependencies
just install

# Desktop development
just dev

# Android development (physical device)
just android-dev

# Android development (emulator)
# Terminal 1: Start emulator (keep running)
just emulator-run
# Terminal 2: Deploy app (after emulator boots)
just android-dev

# Build Android APK
just android-build

# Run all checks (lint, format, typecheck, rust)
just check-all

# View Android logs
just logs
```

### Emulator Setup (one-time)

```bash
just setup-emulator    # Install emulator + system image
just emulator-create   # Create AVD named "cleanscope"
```

**Note:** USB OTG is not supported in emulators. Use a physical device for endoscope testing.

## Environment Variables

`CLEANSCOPE_FRAME_VALIDATION` (`strict` default, `moderate`, `minimal`, `off`), read at app startup, sets how strictly frames are checked for corruption. Validation only logs warnings; corrupted frames are always displayed, never dropped. Levels and usage: `docs/development.md`.

## Device Testing

Endoscope testing needs a physical phone (emulators lack USB OTG) reached over ADB over WiFi, because the phone's single USB-C port holds the camera: `just wifi-setup`, then `just endoscope-test`. Full procedure: the `android-device-testing` skill.

## Architecture

**Frontend (src/):** Svelte 5 with runes syntax. Communicates with Rust via Tauri commands (`invoke()`) and event listeners (`listen()`).

**Backend (src-tauri/):**
- `lib.rs` - Tauri commands, app setup, event emission, display settings
- `usb.rs` - UVC negotiation, YUV conversion, frame streaming
- `libusb_android.rs` - Low-level USB/isochronous transfers, UVC header parsing, frame assembly
- `frame_validation.rs` - Frame corruption detection (row similarity, size, stride checks)

**Android USB Flow:**
1. USB camera plugged in → Android triggers `USB_DEVICE_ATTACHED` intent
2. App auto-launches via AndroidManifest.xml intent filter
3. Permission auto-granted via device_filter.xml matching
4. `usb.rs` gets file descriptor via JNI → UsbManager → UsbDeviceConnection
5. UVC PROBE/COMMIT negotiates format (MJPEG or YUY2) and resolution
6. Isochronous transfers stream video data via `libusb_android.rs`
7. Frames assembled, converted to RGB, emitted to frontend

## Video Pipeline

```
Camera → UVC Negotiation → Isochronous USB → Frame Assembly → Validation → YUV→RGB → Canvas
  (1)         (2)              (3)              (4)             (5)          (6)       (7)
```

**Full technical reference:** See [`docs/VIDEO_PIPELINE.md`](docs/VIDEO_PIPELINE.md) for complete documentation of all parameters, data structures, and processing stages.

**Key files in pipeline:**
| Stage | File | Function |
|-------|------|----------|
| 1. Device discovery | `usb.rs` | `init_usb_handler()`, `get_format_descriptors()` |
| 2. UVC negotiation | `usb.rs` | `start_uvc_streaming_with_resolution()` |
| 3. Isochronous transfers | `libusb_android.rs` | `IsochronousStream`, `iso_transfer_callback` |
| 4. Frame assembly | `libusb_android.rs` | `process_iso_packets()`, `validate_uvc_header()` |
| 5. Frame validation | `frame_validation.rs` | `validate_yuy2_frame()` |
| 6. YUV→RGB conversion | `usb.rs` | `convert_yuv422_to_rgb()`, `stream_frames_yuy2()` |
| 7. Display | `src/App.svelte` | `renderFrame()` |

## Key Modification Points

| Change | File |
|--------|------|
| Add Tauri command | `src-tauri/src/lib.rs` - add `#[tauri::command]` fn, register in `invoke_handler` |
| Add USB device support | `src-tauri/gen/android/.../res/xml/device_filter.xml` - add vendor/product IDs |
| UI changes | `src/App.svelte` |
| Save photo (gallery) | `src-tauri/src/snapshot.rs` (encode + sinks), `MainActivity.saveJpegToGallery` → `GallerySaver.kt` (MediaStore) |
| Store listing, contact details, graphics | `play.toml`, `fastlane/metadata/android/<lang>/` (pushed by `play-listing.yml`; never edit the Play Console) |
| Release notes on Play | `CHANGELOG.md` entries (release-please); preview with `just play whatsnew` |
| JNI callbacks | `src-tauri/src/usb.rs` - `Java_com_cleanscope_app_MainActivity_*` functions |

## Platform Considerations

- Desktop builds compile but USB functionality is stubbed (Android-only via JNI)
- Android builds require: Rust target `aarch64-linux-android`, Android SDK, NDK (`NDK_HOME` env var)
- UVC library commented out in Cargo.toml pending vendored libusb fork for Android

## Debugging Video Issues

For artifacts on device (stripes, tint, shifted rows, black frames), use the `video-artifact-debugging` skill. Format and frame-assembly invariants for the Rust pipeline live in `.claude/rules/video-pipeline.md`, which loads when Rust files under `src-tauri/` are read or edited.

## See Also

**Modular rules** (`.claude/rules/`):
- `development.md` - TDD workflow, Tauri commands, state management patterns
- `testing.md` - Rust/frontend checks, coverage expectations
- `video-pipeline.md` - Frame assembly, video formats, YUV conversion, debugging checklist (loads for `src-tauri/**/*.rs`)

**Architecture Decision Records** (`docs/adrs/`):
- ADR-001: Frame Streaming Architecture (polling pattern)
- ADR-002: JPEG Decoding Strategy (browser-native)
- ADR-003: Resolution Negotiation Protocol (progressive)

**Blueprint** (`docs/blueprint/`):
- `work-overview.md` - Current phase and completed work
- `feature-tracker.json` - Feature status and progress
- `work-orders/` - Detailed task breakdowns
