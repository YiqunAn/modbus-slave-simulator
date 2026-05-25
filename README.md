# Modbus Slave Simulator

An original Apache-2.0 cross-platform Modbus TCP/RTU slave simulator.

## Goals

- Simulate Modbus TCP and RTU slave devices.
- Edit coils, discrete inputs, input registers, and holding registers.
- Inspect request/response traffic.
- Save projects as `.mbsim` files.
- Keep protocol, transport, UI, automation, and persistence modules decoupled.

## Development

Install dependencies:

```powershell
pnpm install
```

Local checks:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

Run the desktop app:

```powershell
pnpm tauri dev
```

See `docs/development.md` for module boundaries and smoke guidance.

## Current Status

Active implementation.

First usable milestone targets:

- Modbus TCP holding registers
- RTU frame handling
- Workbench UI shell
- `.mbsim` project files
- Traffic log panel
