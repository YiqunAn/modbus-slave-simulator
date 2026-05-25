# Modbus Slave Simulator

An original Apache-2.0 cross-platform Modbus TCP/RTU slave simulator.

## Goals

- Simulate Modbus TCP and RTU slave devices.
- Edit coils, discrete inputs, input registers, and holding registers.
- Inspect request/response traffic.
- Save projects as `.mbsim` files.
- Keep protocol, transport, UI, automation, and persistence modules decoupled.

## Development

```powershell
pnpm install
cargo test --workspace
pnpm test
pnpm tauri dev
```
