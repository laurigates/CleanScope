# Development

## USB Endoscope Testing with ADB over WiFi

Most Android phones have a single USB-C port. Use ADB over WiFi to deploy and debug while the endoscope is connected:

```bash
# Step 1: Connect phone via USB, run setup
just wifi-setup

# Step 2: Unplug USB cable

# Step 3: Plug endoscope into USB-C port

# Step 4: Deploy and watch logs
just endoscope-test
```

For reconnection without USB (if WiFi pairing persists):
```bash
just wifi-connect 192.168.0.25  # Replace with your phone's IP
```

## Testing

### Frontend Tests

```bash
# Run E2E tests with Playwright
npm run test:e2e

# Run with browser visible for debugging
npm run test:e2e:headed
```

### Rust Tests

Rust unit and integration tests compile and run on desktop. Android tests require additional setup:

```bash
# Run Rust tests (desktop)
cd src-tauri && cargo test

# Type-check Rust code
just rust-check

# Run clippy linter
just rust-clippy
```

### Integration Testing

Use the endoscope testing workflow to validate end-to-end behavior:

```bash
just endoscope-test
```

This builds, deploys, launches the app, and streams logs while you test with an actual endoscope.

## Environment Variables

### CLEANSCOPE_FRAME_VALIDATION

Controls frame corruption detection strictness:

| Value | Behavior |
|-------|----------|
| `strict` (default) | Row similarity + size + alignment checks. Detects banding and shearing. |
| `moderate` | Size checks only (10% tolerance) |
| `minimal` | Only massive size mismatches (2x tolerance) |
| `off` | No validation, best performance |

Usage:
```bash
CLEANSCOPE_FRAME_VALIDATION=moderate just android-dev
```
