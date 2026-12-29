---
created: 2026-12-29
modified: 2026-12-29
reviewed: 2026-12-29
name: video-artifact-debugging
description: Diagnose CleanScope video artifacts on device - stripes, interlacing, shearing, green/magenta tint, shifted rows, black frames - from symptom to cause, debug UI controls, and logcat patterns. Use when the endoscope feed looks wrong, frames are corrupted or black, colours are off, or frame-validation warnings appear in logs.
allowed-tools: Bash, Read, Grep, Glob
---

# Video Artifact Debugging

Debug the pipeline stage by stage, left to right (camera, UVC negotiation, isochronous USB, frame assembly, validation, YUV to RGB, canvas). Before changing code, read `.claude/rules/video-pipeline.md` (frame-assembly and usbfs invariants, format notes, debugging checklist) and `docs/VIDEO_PIPELINE.md` (full parameter reference).

## Common artifacts and causes

| Artifact | Likely Cause | Fix |
|----------|--------------|-----|
| Horizontal stripes/interlacing | Frame boundary misalignment | Check `process_iso_packets` buffer handling |
| Diagonal stripes/shearing | Stride mismatch | Adjust stride via UI or check `actual_stride` calculation |
| Green/magenta tint | Wrong YUV format (YUYV vs UYVY) | Toggle YUV format in UI |
| Shifted/offset rows | UVC headers treated as pixel data | Check `validate_uvc_header()` |
| Black frames | Format detection failed | Check MJPEG skip toggle, verify frame size |

## UVC header validation

- Headers are 2-12 bytes with EOH bit (0x80) in byte 1
- Cheap cameras may not follow spec strictly (reserved bits set, length mismatches)
- `validate_uvc_header()` uses relaxed validation - trusts length if EOH is set
- If headers are rejected, their bytes get added as pixel data → corruption

## Debug UI controls

Shown in debug builds. In a release build they are hidden: tap the version label in the status bar seven times in a row to show them (seven more taps hide them; the state resets when the app restarts). The resolution and Save photo buttons are always shown.

- Width/Height/Stride/Offset buttons: Override auto-detected values
- MJPEG toggle: Skip MJPEG detection, force YUY2
- YUV toggle: Switch between YUYV and UYVY byte order
- Capture button: Save raw and RGB frames for offline analysis

## Useful log patterns

```bash
# Watch frame assembly
adb logcat -s RustStdoutStderr:* | grep -E "frame|Frame|YUY2|MJPEG|header"

# Check for suspicious packets (headers treated as data)
adb logcat -s RustStdoutStderr:* | grep "SUSPICIOUS"

# Watch stride/resolution detection
adb logcat -s RustStdoutStderr:* | grep -E "stride|resolution|width|height"

# Watch frame validation warnings (levels: docs/development.md)
adb logcat -s RustStdoutStderr:* | grep -E "validation|row_diff|size_ratio"
```
