---
created: 2026-12-29
modified: 2026-12-29
reviewed: 2026-12-29
name: android-device-testing
description: Deploy and test CleanScope on a physical Android phone with the USB endoscope attached, using ADB over WiFi because the phone's only USB-C port holds the camera. Use when deploying to a phone, testing with the endoscope, setting up or reconnecting ADB over WiFi, or when the app does not launch or get USB permission on device.
allowed-tools: Bash, Read
---

# Android Device Testing (ADB over WiFi)

Emulators lack USB OTG, so endoscope testing needs a physical phone. Most phones have a single USB-C port, which the endoscope occupies, so deploy and debug over WiFi.

## Quick start (justfile recipes)

```bash
just wifi-setup      # Automated: enable tcpip, detect IP, connect (requires USB)
just wifi-connect    # Reconnect to known IP without USB (default: 192.168.0.25)
just wifi-status     # Check connection type (WiFi vs USB)
just wifi-deploy     # Build + install + launch in one command
just endoscope-test  # Full workflow: deploy + stream logs
```

## Setup procedure

1. Connect the phone via USB (temporarily, for initial setup).
2. Run `just wifi-setup`. It enables TCP/IP mode, detects the phone's IP, and connects.
3. Unplug the USB cable. ADB now runs over WiFi.
4. Run `just endoscope-test`. It builds, installs, launches the app, and streams logs.
5. Plug the endoscope into the phone's USB-C port.

Requirements:

- Phone and computer on the same network.
- Vite is configured with `host: "0.0.0.0"` in `vite.config.ts` for network access.

## Reconnection

- The connection persists until the phone reboots.
- Check status: `just wifi-status`.
- If the connection drops: `just wifi-connect` (no USB needed if the IP is unchanged).
- For a new IP or first-time setup: `just wifi-setup` (requires USB).

## Alternative: native wireless debugging (Android 11+)

1. **Settings > Developer Options > Wireless debugging**.
2. Enable it and tap to view the pairing code and port.
3. Pair: `adb pair <IP>:<PAIRING_PORT>` (enter the pairing code when prompted).
4. Connect: `adb connect <IP>:<DEBUG_PORT>`.

This method survives reboots after the initial pairing.

## What to verify on device

- The app launches when the endoscope is plugged in (intent filter).
- USB permission is auto-granted (no dialog).
- The video feed displays in the UI.
- Logs show frame reception: `just logs`, or `adb logcat -s CleanScope:*`.

## Known pitfalls

- Reinstalling the app (`just wifi-deploy`) can drop the USB permission grant ("User has not given … permission to access device"). Unplug and replug the camera to re-trigger `USB_DEVICE_ATTACHED`.
- Android-only code (`libusb_android.rs` and its `#[cfg(test)]` module) is not compiled by desktop `cargo test`/`cargo clippy`. Only an Android build (`just wifi-deploy`) checks it.
- For video artifacts once the feed is up, use the `video-artifact-debugging` skill.
