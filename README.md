# Modbus Slave Simulator

An original Apache-2.0 cross-platform Modbus TCP/RTU slave simulator.

## Goals

- Simulate Modbus TCP and RTU slave devices.
- Edit coils, discrete inputs, input registers, and holding registers.
- Inspect request/response traffic.
- Save projects as `.mbsim` files.
- Keep protocol, transport, UI, automation, and persistence modules decoupled.

## Development

Current scaffold checks:

```powershell
pnpm install
cargo metadata --no-deps --format-version 1
```

After Rust crates are added:

```powershell
cargo test --workspace
```

After the frontend scaffold is added:

```powershell
pnpm test
pnpm tauri dev
```

Current local checks:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

## Current Status

Active implementation.

First usable milestone targets:

- Modbus TCP holding registers
- RTU frame handling
- Workbench UI shell
- `.mbsim` project files
- Traffic log panel
