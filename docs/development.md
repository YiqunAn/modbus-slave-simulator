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

## Module Boundaries

- `modbus-core`: protocol types, register storage, function handling, RTU frames, MBAP headers, CRC, and protocol errors.
- `simulation-engine`: in-memory slave models, runtime state, event emission, and scripted behavior hooks.
- `transport-tcp`: TCP listener/server integration that adapts Modbus TCP requests to the simulation engine.
- `transport-serial`: serial/RTU listener integration that adapts Modbus RTU frames to the simulation engine.
- `project-format`: `.mbsim` package schema, import/export, and persistence compatibility.
- `src`: React workbench UI, client API bindings, register editing, and traffic log views.
- `src-tauri`: desktop shell, Tauri commands, app state wiring, and native event bridge.
