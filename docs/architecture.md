# Architecture

CleanScope is built with a clean separation between frontend and backend:

**Frontend** (`src/`): Svelte 5 with reactive runes syntax. Communicates with Rust backend via Tauri commands (`invoke()`) and event listeners (`listen()`).

**Backend** (`src-tauri/`):
- `lib.rs` - Tauri commands, app initialization, event emission, display settings
- `usb.rs` - UVC negotiation, format detection, YUV→RGB conversion, frame streaming
- `libusb_android.rs` - Low-level USB/isochronous transfers, UVC header parsing, frame assembly
- `frame_validation.rs` - Frame corruption detection (row similarity, size, stride checks)

## Android USB Flow

1. USB endoscope plugged in → Android triggers `USB_DEVICE_ATTACHED` intent
2. App auto-launches via AndroidManifest.xml intent filter
3. Permission auto-granted via device_filter.xml USB device matching
4. Rust backend gets file descriptor via JNI → UsbManager → UsbDeviceConnection
5. UVC PROBE/COMMIT negotiates video format (MJPEG or YUY2) and resolution
6. Isochronous USB transfers stream video data
7. Frames are assembled, validated, converted to RGB, emitted to frontend
8. Frontend renders frames on canvas at 30+ FPS

## Video Pipeline

```
Endoscope → USB Transfer → Frame Assembly → Validation → YUV→RGB → Canvas
```

**For technical depth**, see:
- [`docs/VIDEO_PIPELINE.md`](VIDEO_PIPELINE.md) - Complete video processing documentation
- [`docs/blueprint/feature-tracker.json`](blueprint/feature-tracker.json) - Feature status and progress
- [`docs/adrs/`](adrs/) - Architecture Decision Records
