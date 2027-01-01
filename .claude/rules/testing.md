# Testing Requirements

## Rust Backend

Run checks before committing:
```bash
cargo check
cargo clippy
cargo test
```

## Frontend

Type-check Svelte/TypeScript:
```bash
npm run check
```

## Android Testing

Test on a physical device (emulators lack USB OTG). Deploy and verify procedure: the `android-device-testing` skill.

## Coverage Expectations

- Tauri commands: Unit tests for business logic
- USB handling: Integration tests where possible, manual device testing required
- Frontend: Component tests for UI state transitions
