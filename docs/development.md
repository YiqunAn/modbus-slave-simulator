# Development

## Local Checks

Run these before opening a PR or handing off a task:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

## Run Desktop App

```powershell
pnpm tauri dev
```

For local desktop work, prefer the helper because it finds a free Vite port and
passes that URL into Tauri:

```powershell
pnpm dev:desktop
```

## Module Boundaries

- `crates/modbus-core`: protocol types, register storage, function handling, RTU frames, MBAP headers, CRC, and protocol errors.
- `crates/simulation-engine`: in-memory slave models, runtime state, rule definitions, rule validation, rule evaluation, fault decisions, and event emission.
- `crates/transport-tcp`: TCP listener/server integration and narrow behavior hooks. It should not know how rules match requests.
- `crates/transport-serial`: serial/RTU listener integration and narrow behavior hooks. It should not know how rules match requests.
- `crates/project-format`: `.mbsim` package schema, import/export, and persistence compatibility.
- `crates/automation`: lightweight formula evaluation and future automation primitives.
- `src`: React workbench UI, client API bindings, register editing, Rules workspace, and traffic log views.
- `src-tauri`: desktop shell, Tauri commands, app state wiring, and native event bridge.

## Rules And Faults

- UI-configured rules are the primary workflow. Avoid adding device-specific
  templates or fixed pump/valve behavior to the generic simulator.
- Rule import/export uses standalone JSON files; full projects still use
  `.mbsim` packages.
- Request matching and rule decisions belong in `simulation-engine` or
  `src-tauri` orchestration helpers, not in transport crates.
- Transport crates may expose hooks for delay, no response, forced exception,
  disconnect, and CRC corruption, but they should stay protocol/IO focused.
- Full user scripting is intentionally out of scope for the preview. Keep
  formulas inside the allowlisted evaluator in `crates/automation`.
