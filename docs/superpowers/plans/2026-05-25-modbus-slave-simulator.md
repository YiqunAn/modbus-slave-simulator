# Modbus Slave Simulator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a cross-platform open-source Modbus TCP/RTU slave simulator with a modern Workbench UI, modular Rust backend, `.mbsim` project files, import helpers, traffic logs, formatting tools, and automation hooks.

**Architecture:** Use a Rust workspace for protocol, transports, simulation, automation, and project persistence. Use Tauri as the desktop shell and React/TypeScript for the Workbench UI. The protocol core remains independent from UI, transport, scripting, and persistence.

**Tech Stack:** Rust 1.95+, Tauri 2, React, TypeScript, Vite, pnpm, Tokio, serde, serialport, zip, isolated JavaScript runtime, Vitest, Playwright.

---

## Scope Check

The approved design covers several subsystems. This plan keeps them in one ordered product plan because they form one vertical desktop application, but it splits execution into independent tasks with verification and commits after each task. If time pressure appears, stop after Task 10 for the first usable TCP-only alpha, then continue Task 11 onward.

## File Structure

Create this structure:

```text
E:/indie_business/modbus_slave/
  Cargo.toml
  LICENSE
  README.md
  package.json
  pnpm-workspace.yaml
  docs/superpowers/specs/2026-05-25-modbus-slave-simulator-design.md
  docs/superpowers/plans/2026-05-25-modbus-slave-simulator.md
  crates/
    modbus-core/
      Cargo.toml
      src/lib.rs
      src/types.rs
      src/error.rs
      src/crc.rs
      src/frame/mod.rs
      src/frame/mbap.rs
      src/frame/rtu.rs
      src/registers.rs
      src/functions.rs
    simulation-engine/
      Cargo.toml
      src/lib.rs
      src/model.rs
      src/runtime.rs
      src/events.rs
      src/behavior.rs
    project-format/
      Cargo.toml
      src/lib.rs
      src/schema.rs
      src/package.rs
      src/import.rs
    transport-tcp/
      Cargo.toml
      src/lib.rs
      src/server.rs
    transport-serial/
      Cargo.toml
      src/lib.rs
      src/server.rs
    automation/
      Cargo.toml
      src/lib.rs
      src/rules.rs
      src/js_host.rs
  src-tauri/
    Cargo.toml
    tauri.conf.json
    src/main.rs
    src/commands.rs
    src/state.rs
    src/events.rs
  src/
    main.tsx
    App.tsx
    styles.css
    api/client.ts
    api/types.ts
    state/projectStore.ts
    components/workbench/Workbench.tsx
    components/workbench/Sidebar.tsx
    components/workbench/Toolbar.tsx
    components/registers/RegisterGrid.tsx
    components/registers/RegisterInspector.tsx
    components/logs/TrafficLog.tsx
    components/import/ImportDialog.tsx
    domain/formatting.ts
    domain/addressing.ts
  tests/
    fixtures/basic-project.mbsim
```

Boundary rules:

- `crates/modbus-core` has no dependency on Tauri, Tokio networking, serial ports, JavaScript runtimes, zip, or React.
- `crates/transport-*` depend on `modbus-core` and `simulation-engine`, never on `project-format` or UI.
- `crates/automation` exposes a narrow API and does not expose internal `simulation-engine` structs to scripts.
- `src-tauri` is the only bridge between Rust services and frontend commands/events.
- `src` never parses raw Modbus frames.

---

## Task 1: Scaffold Workspace and Tooling

**Files:**

- Create: `Cargo.toml`
- Create: `package.json`
- Create: `pnpm-workspace.yaml`
- Create: `LICENSE`
- Create: `README.md`
- Modify: `.gitignore`

- [ ] **Step 1: Verify tools**

Run:

```powershell
cargo --version
rustc --version
node --version
pnpm --version
```

Expected: commands print versions. The current verified environment has `cargo 1.95.0`, `rustc 1.95.0`, `node v24.13.1`, and `pnpm 10.30.3`.

- [ ] **Step 2: Create Rust workspace file**

Write `Cargo.toml`:

```toml
[workspace]
members = [
  # Add crate members in the task that creates each crate.
]
resolver = "2"

[workspace.package]
edition = "2024"
license = "Apache-2.0"
authors = ["Modbus Slave Simulator contributors"]

[workspace.dependencies]
anyhow = "1"
bytes = "1"
chrono = { version = "0.4", features = ["serde"] }
crc = "3"
boa_engine = "0.21.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serialport = "4"
thiserror = "2"
tokio = { version = "1", features = ["full"] }
uuid = { version = "1", features = ["serde", "v4"] }
zip = "2"
```

- [ ] **Step 3: Create frontend package files**

Write `package.json`:

```json
{
  "name": "modbus-slave-simulator",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview",
    "tauri": "tauri",
    "test": "vitest run",
    "test:ui": "vitest",
    "e2e": "playwright test"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.0.0",
    "clsx": "^2.1.1",
    "lucide-react": "^0.468.0",
    "react": "^19.0.0",
    "react-dom": "^19.0.0",
    "zustand": "^5.0.0"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2.0.0",
    "@testing-library/jest-dom": "^6.6.0",
    "@testing-library/react": "^16.0.0",
    "@types/react": "^19.0.0",
    "@types/react-dom": "^19.0.0",
    "@vitejs/plugin-react": "^4.3.0",
    "typescript": "^5.6.0",
    "vite": "^6.0.0",
    "vitest": "^2.1.0",
    "playwright": "^1.49.0"
  }
}
```

Write `pnpm-workspace.yaml`:

```yaml
packages:
  - "."
```

- [ ] **Step 4: Create license and README**

Write `LICENSE` using the Apache License 2.0 text.

Write `README.md`:

```markdown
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
```

Update `.gitignore` to include:

```gitignore
.superpowers/
node_modules/
dist/
target/
  src-tauri/target/
*.log
*.tmp
.env
```

- [ ] **Step 5: Install dependencies**

Run:

```powershell
pnpm install
```

Expected: lockfile created and dependencies installed.

- [ ] **Step 6: Commit scaffold**

Run:

```powershell
git add Cargo.toml package.json pnpm-workspace.yaml LICENSE README.md .gitignore pnpm-lock.yaml
git commit -m "chore: scaffold workspace tooling"
```

Expected: commit succeeds.

---

## Task 2: Build `modbus-core` Types, Errors, and CRC

**Files:**

- Create: `crates/modbus-core/Cargo.toml`
- Create: `crates/modbus-core/src/lib.rs`
- Create: `crates/modbus-core/src/types.rs`
- Create: `crates/modbus-core/src/error.rs`
- Create: `crates/modbus-core/src/crc.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml`:

```toml
[workspace]
members = [
  "crates/modbus-core",
]
resolver = "2"

[workspace.package]
edition = "2024"
license = "Apache-2.0"
authors = ["Modbus Slave Simulator contributors"]

[workspace.dependencies]
anyhow = "1"
bytes = "1"
chrono = { version = "0.4", features = ["serde"] }
crc = "3"
boa_engine = "0.21.1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serialport = "4"
thiserror = "2"
tokio = { version = "1", features = ["full"] }
uuid = { version = "1", features = ["serde", "v4"] }
zip = "2"
```

Write `crates/modbus-core/Cargo.toml`:

```toml
[package]
name = "modbus-core"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
serde.workspace = true
thiserror.workspace = true

[dev-dependencies]
serde_json.workspace = true
```

- [ ] **Step 2: Write failing tests for CRC and basic types**

Write `crates/modbus-core/src/lib.rs`:

```rust
pub mod crc;
pub mod error;
pub mod types;
```

Write `crates/modbus-core/src/crc.rs`:

```rust
pub fn crc16_modbus(_bytes: &[u8]) -> u16 {
    0
}

#[cfg(test)]
mod tests {
    use super::crc16_modbus;

    #[test]
    fn calculates_known_modbus_crc() {
        let frame = [0x01, 0x03, 0x00, 0x00, 0x00, 0x0A];
        assert_eq!(crc16_modbus(&frame), 0xCDC5);
    }
}
```

Write `crates/modbus-core/src/types.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataArea {
    Coils,
    DiscreteInputs,
    InputRegisters,
    HoldingRegisters,
}

#[cfg(test)]
mod tests {
    use super::DataArea;

    #[test]
    fn data_area_serializes_to_clear_names() {
        let json = serde_json::to_string(&DataArea::HoldingRegisters).unwrap();
        assert_eq!(json, "\"HoldingRegisters\"");
    }
}
```

Write `crates/modbus-core/src/error.rs`:

```rust
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ModbusError {
    #[error("unsupported function code {0:#04x}")]
    UnsupportedFunction(u8),
}
```

- [ ] **Step 3: Run tests and verify failure**

Run:

```powershell
cargo test -p modbus-core
```

Expected: `calculates_known_modbus_crc` fails because `crc16_modbus` has the intentionally incomplete first implementation.

- [ ] **Step 4: Implement CRC and core types**

Replace `crates/modbus-core/src/crc.rs` with:

```rust
pub fn crc16_modbus(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for byte in bytes {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            if crc & 0x0001 != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::crc16_modbus;

    #[test]
    fn calculates_known_modbus_crc() {
        let frame = [0x01, 0x03, 0x00, 0x00, 0x00, 0x0A];
        assert_eq!(crc16_modbus(&frame), 0xCDC5);
    }
}
```

Extend `crates/modbus-core/src/types.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataArea {
    Coils,
    DiscreteInputs,
    InputRegisters,
    HoldingRegisters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FunctionCode {
    ReadCoils = 0x01,
    ReadDiscreteInputs = 0x02,
    ReadHoldingRegisters = 0x03,
    ReadInputRegisters = 0x04,
    WriteSingleCoil = 0x05,
    WriteSingleRegister = 0x06,
    WriteMultipleCoils = 0x0F,
    WriteMultipleRegisters = 0x10,
    MaskWriteRegister = 0x16,
    ReadWriteMultipleRegisters = 0x17,
}

impl TryFrom<u8> for FunctionCode {
    type Error = crate::error::ModbusError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(Self::ReadCoils),
            0x02 => Ok(Self::ReadDiscreteInputs),
            0x03 => Ok(Self::ReadHoldingRegisters),
            0x04 => Ok(Self::ReadInputRegisters),
            0x05 => Ok(Self::WriteSingleCoil),
            0x06 => Ok(Self::WriteSingleRegister),
            0x0F => Ok(Self::WriteMultipleCoils),
            0x10 => Ok(Self::WriteMultipleRegisters),
            0x16 => Ok(Self::MaskWriteRegister),
            0x17 => Ok(Self::ReadWriteMultipleRegisters),
            other => Err(crate::error::ModbusError::UnsupportedFunction(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddressRange {
    pub start: u16,
    pub quantity: u16,
}

impl AddressRange {
    pub fn end_exclusive(self) -> Option<u32> {
        u32::from(self.start).checked_add(u32::from(self.quantity))
    }
}

#[cfg(test)]
mod tests {
    use super::{AddressRange, DataArea, FunctionCode};

    #[test]
    fn data_area_serializes_to_clear_names() {
        let json = serde_json::to_string(&DataArea::HoldingRegisters).unwrap();
        assert_eq!(json, "\"HoldingRegisters\"");
    }

    #[test]
    fn parses_supported_function_code() {
        assert_eq!(FunctionCode::try_from(0x03).unwrap(), FunctionCode::ReadHoldingRegisters);
    }

    #[test]
    fn rejects_unsupported_function_code() {
        assert!(FunctionCode::try_from(0x7F).is_err());
    }

    #[test]
    fn computes_address_end_exclusive() {
        let range = AddressRange { start: 10, quantity: 5 };
        assert_eq!(range.end_exclusive(), Some(15));
    }
}
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cargo test -p modbus-core
```

Expected: all `modbus-core` tests pass.

- [ ] **Step 6: Commit**

Run:

```powershell
git add Cargo.toml crates/modbus-core
git commit -m "feat: add Modbus core primitives"
```

Expected: commit succeeds.

---

## Task 3: Implement Register Store and Core Function Handlers

**Files:**

- Modify: `crates/modbus-core/src/lib.rs`
- Create: `crates/modbus-core/src/registers.rs`
- Create: `crates/modbus-core/src/functions.rs`
- Modify: `crates/modbus-core/src/error.rs`
- Modify: `crates/modbus-core/src/types.rs`

- [ ] **Step 1: Write failing register store tests**

Append to `crates/modbus-core/src/lib.rs`:

```rust
pub mod functions;
pub mod registers;
```

Write `crates/modbus-core/src/registers.rs`:

```rust
use crate::types::DataArea;

#[derive(Debug, Clone)]
pub struct RegisterStore;

impl RegisterStore {
    pub fn new_full_range() -> Self {
        Self
    }

    pub fn read_bit(&self, _area: DataArea, _address: u16) -> Option<bool> {
        None
    }

    pub fn write_register(&mut self, _area: DataArea, _address: u16, _value: u16) -> bool {
        false
    }

    pub fn read_register(&self, _area: DataArea, _address: u16) -> Option<u16> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::RegisterStore;
    use crate::types::DataArea;

    #[test]
    fn initializes_full_range_to_zero() {
        let store = RegisterStore::new_full_range();
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 65535), Some(0));
        assert_eq!(store.read_bit(DataArea::Coils, 65535), Some(false));
    }

    #[test]
    fn writes_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 7, 1234));
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 7), Some(1234));
    }
}
```

- [ ] **Step 2: Run tests and verify failure**

Run:

```powershell
cargo test -p modbus-core registers
```

Expected: both tests fail because the store has the intentionally incomplete first implementation.

- [ ] **Step 3: Implement store**

Replace `crates/modbus-core/src/registers.rs`:

```rust
use crate::types::DataArea;

const REGISTER_COUNT: usize = 65_536;

#[derive(Debug, Clone)]
pub struct RegisterStore {
    coils: Vec<bool>,
    discrete_inputs: Vec<bool>,
    input_registers: Vec<u16>,
    holding_registers: Vec<u16>,
}

impl RegisterStore {
    pub fn new_full_range() -> Self {
        Self {
            coils: vec![false; REGISTER_COUNT],
            discrete_inputs: vec![false; REGISTER_COUNT],
            input_registers: vec![0; REGISTER_COUNT],
            holding_registers: vec![0; REGISTER_COUNT],
        }
    }

    pub fn read_bit(&self, area: DataArea, address: u16) -> Option<bool> {
        match area {
            DataArea::Coils => self.coils.get(address as usize).copied(),
            DataArea::DiscreteInputs => self.discrete_inputs.get(address as usize).copied(),
            DataArea::InputRegisters | DataArea::HoldingRegisters => None,
        }
    }

    pub fn write_bit(&mut self, area: DataArea, address: u16, value: bool) -> bool {
        match area {
            DataArea::Coils => {
                self.coils[address as usize] = value;
                true
            }
            DataArea::DiscreteInputs | DataArea::InputRegisters | DataArea::HoldingRegisters => false,
        }
    }

    pub fn read_register(&self, area: DataArea, address: u16) -> Option<u16> {
        match area {
            DataArea::InputRegisters => self.input_registers.get(address as usize).copied(),
            DataArea::HoldingRegisters => self.holding_registers.get(address as usize).copied(),
            DataArea::Coils | DataArea::DiscreteInputs => None,
        }
    }

    pub fn write_register(&mut self, area: DataArea, address: u16, value: u16) -> bool {
        match area {
            DataArea::HoldingRegisters => {
                self.holding_registers[address as usize] = value;
                true
            }
            DataArea::Coils | DataArea::DiscreteInputs | DataArea::InputRegisters => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RegisterStore;
    use crate::types::DataArea;

    #[test]
    fn initializes_full_range_to_zero() {
        let store = RegisterStore::new_full_range();
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 65535), Some(0));
        assert_eq!(store.read_bit(DataArea::Coils, 65535), Some(false));
    }

    #[test]
    fn writes_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 7, 1234));
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 7), Some(1234));
    }
}
```

- [ ] **Step 4: Add function handler tests**

Write `crates/modbus-core/src/functions.rs`:

```rust
use crate::registers::RegisterStore;

pub fn read_holding_registers(_store: &RegisterStore, _start: u16, _quantity: u16) -> Vec<u16> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::read_holding_registers;
    use crate::{registers::RegisterStore, types::DataArea};

    #[test]
    fn reads_multiple_holding_registers() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 1, 11));
        assert!(store.write_register(DataArea::HoldingRegisters, 2, 22));
        assert_eq!(read_holding_registers(&store, 1, 2), vec![11, 22]);
    }
}
```

- [ ] **Step 5: Run function test and verify failure**

Run:

```powershell
cargo test -p modbus-core reads_multiple_holding_registers
```

Expected: test fails because the handler returns an empty vector.

- [ ] **Step 6: Implement handler**

Replace `crates/modbus-core/src/functions.rs`:

```rust
use crate::{registers::RegisterStore, types::DataArea};

pub fn read_holding_registers(store: &RegisterStore, start: u16, quantity: u16) -> Vec<u16> {
    (0..quantity)
        .filter_map(|offset| store.read_register(DataArea::HoldingRegisters, start + offset))
        .collect()
}

pub fn write_single_register(store: &mut RegisterStore, address: u16, value: u16) -> bool {
    store.write_register(DataArea::HoldingRegisters, address, value)
}

#[cfg(test)]
mod tests {
    use super::{read_holding_registers, write_single_register};
    use crate::{registers::RegisterStore, types::DataArea};

    #[test]
    fn reads_multiple_holding_registers() {
        let mut store = RegisterStore::new_full_range();
        assert!(store.write_register(DataArea::HoldingRegisters, 1, 11));
        assert!(store.write_register(DataArea::HoldingRegisters, 2, 22));
        assert_eq!(read_holding_registers(&store, 1, 2), vec![11, 22]);
    }

    #[test]
    fn writes_single_holding_register() {
        let mut store = RegisterStore::new_full_range();
        assert!(write_single_register(&mut store, 9, 900));
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 9), Some(900));
    }
}
```

- [ ] **Step 7: Run tests**

Run:

```powershell
cargo test -p modbus-core
```

Expected: all `modbus-core` tests pass.

- [ ] **Step 8: Commit**

Run:

```powershell
git add crates/modbus-core
git commit -m "feat: add register store and basic handlers"
```

Expected: commit succeeds.

---

## Task 4: Add MBAP and RTU Frame Parsing

**Files:**

- Modify: `crates/modbus-core/src/lib.rs`
- Create: `crates/modbus-core/src/frame/mod.rs`
- Create: `crates/modbus-core/src/frame/mbap.rs`
- Create: `crates/modbus-core/src/frame/rtu.rs`
- Modify: `crates/modbus-core/src/error.rs`

- [ ] **Step 1: Wire frame modules**

Update `crates/modbus-core/src/lib.rs`:

```rust
pub mod crc;
pub mod error;
pub mod frame;
pub mod functions;
pub mod registers;
pub mod types;
```

Write `crates/modbus-core/src/frame/mod.rs`:

```rust
pub mod mbap;
pub mod rtu;
```

- [ ] **Step 2: Write failing MBAP parser test**

Write `crates/modbus-core/src/frame/mbap.rs`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MbapFrame {
    pub transaction_id: u16,
    pub protocol_id: u16,
    pub unit_id: u8,
    pub pdu: Vec<u8>,
}

pub fn parse_mbap(_bytes: &[u8]) -> Result<MbapFrame, crate::error::ModbusError> {
    Err(crate::error::ModbusError::MalformedFrame("incomplete parser".into()))
}

#[cfg(test)]
mod tests {
    use super::parse_mbap;

    #[test]
    fn parses_mbap_frame() {
        let raw = [0x00, 0x2A, 0x00, 0x00, 0x00, 0x06, 0x01, 0x03, 0x00, 0x00, 0x00, 0x01];
        let parsed = parse_mbap(&raw).unwrap();
        assert_eq!(parsed.transaction_id, 42);
        assert_eq!(parsed.protocol_id, 0);
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x00, 0x00, 0x00, 0x01]);
    }
}
```

Extend `crates/modbus-core/src/error.rs`:

```rust
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ModbusError {
    #[error("unsupported function code {0:#04x}")]
    UnsupportedFunction(u8),
    #[error("malformed frame: {0}")]
    MalformedFrame(String),
    #[error("crc mismatch")]
    CrcMismatch,
}
```

- [ ] **Step 3: Run MBAP test and verify failure**

Run:

```powershell
cargo test -p modbus-core parses_mbap_frame
```

Expected: test fails with `MalformedFrame("incomplete parser")`.

- [ ] **Step 4: Implement MBAP parser**

Replace `parse_mbap` in `crates/modbus-core/src/frame/mbap.rs`:

```rust
pub fn parse_mbap(bytes: &[u8]) -> Result<MbapFrame, crate::error::ModbusError> {
    if bytes.len() < 8 {
        return Err(crate::error::ModbusError::MalformedFrame("MBAP frame shorter than 8 bytes".into()));
    }
    let transaction_id = u16::from_be_bytes([bytes[0], bytes[1]]);
    let protocol_id = u16::from_be_bytes([bytes[2], bytes[3]]);
    let length = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if protocol_id != 0 {
        return Err(crate::error::ModbusError::MalformedFrame("protocol id must be 0".into()));
    }
    if length == 0 || bytes.len() != 6 + length {
        return Err(crate::error::ModbusError::MalformedFrame("MBAP length does not match payload".into()));
    }
    Ok(MbapFrame {
        transaction_id,
        protocol_id,
        unit_id: bytes[6],
        pdu: bytes[7..].to_vec(),
    })
}
```

- [ ] **Step 5: Write and implement RTU parser**

Write `crates/modbus-core/src/frame/rtu.rs`:

```rust
use crate::crc::crc16_modbus;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtuFrame {
    pub unit_id: u8,
    pub pdu: Vec<u8>,
}

pub fn parse_rtu(bytes: &[u8]) -> Result<RtuFrame, crate::error::ModbusError> {
    if bytes.len() < 4 {
        return Err(crate::error::ModbusError::MalformedFrame("RTU frame shorter than 4 bytes".into()));
    }
    let split = bytes.len() - 2;
    let expected = u16::from_le_bytes([bytes[split], bytes[split + 1]]);
    let actual = crc16_modbus(&bytes[..split]);
    if expected != actual {
        return Err(crate::error::ModbusError::CrcMismatch);
    }
    Ok(RtuFrame {
        unit_id: bytes[0],
        pdu: bytes[1..split].to_vec(),
    })
}

pub fn build_rtu(unit_id: u8, pdu: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(pdu.len() + 3);
    bytes.push(unit_id);
    bytes.extend_from_slice(pdu);
    let crc = crc16_modbus(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::{build_rtu, parse_rtu};

    #[test]
    fn builds_and_parses_rtu_frame() {
        let frame = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        let parsed = parse_rtu(&frame).unwrap();
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x00, 0x00, 0x00, 0x01]);
    }

    #[test]
    fn rejects_bad_crc() {
        let mut frame = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        frame[2] = 0xFF;
        assert!(parse_rtu(&frame).is_err());
    }
}
```

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test -p modbus-core
```

Expected: all `modbus-core` tests pass.

- [ ] **Step 7: Commit**

Run:

```powershell
git add crates/modbus-core
git commit -m "feat: add Modbus TCP and RTU frame parsing"
```

Expected: commit succeeds.

---

## Task 5: Build `simulation-engine` Runtime Model

**Files:**

- Create: `crates/simulation-engine/Cargo.toml`
- Create: `crates/simulation-engine/src/lib.rs`
- Create: `crates/simulation-engine/src/model.rs`
- Create: `crates/simulation-engine/src/events.rs`
- Create: `crates/simulation-engine/src/behavior.rs`
- Create: `crates/simulation-engine/src/runtime.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
]
```

Write `crates/simulation-engine/Cargo.toml`:

```toml
[package]
name = "simulation-engine"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
chrono.workspace = true
modbus-core = { path = "../modbus-core" }
serde.workspace = true
thiserror.workspace = true
tokio.workspace = true
uuid.workspace = true
```

- [ ] **Step 2: Write runtime model**

Write `crates/simulation-engine/src/lib.rs`:

```rust
pub mod behavior;
pub mod events;
pub mod model;
pub mod runtime;
```

Write `crates/simulation-engine/src/model.rs`:

```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlaveConfig {
    pub id: Uuid,
    pub name: String,
    pub unit_id: u8,
    pub transport: TransportConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TransportConfig {
    Tcp { bind: String, port: u16 },
    Rtu { port_name: String, baud_rate: u32, parity: String, data_bits: u8, stop_bits: u8 },
}

impl SlaveConfig {
    pub fn tcp(name: impl Into<String>, unit_id: u8, port: u16) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            unit_id,
            transport: TransportConfig::Tcp { bind: "127.0.0.1".into(), port },
        }
    }
}
```

Write `crates/simulation-engine/src/events.rs`:

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrafficEvent {
    pub id: Uuid,
    pub at: DateTime<Utc>,
    pub slave_id: Uuid,
    pub unit_id: u8,
    pub function_code: u8,
    pub request_hex: String,
    pub response_hex: String,
    pub elapsed_ms: u64,
    pub status: TrafficStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum TrafficStatus {
    Ok,
    Exception { code: u8 },
    TransportError { message: String },
}
```

Write `crates/simulation-engine/src/behavior.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BehaviorConfig {
    pub response_delay_ms: u64,
    pub force_timeout: bool,
    pub force_disconnect: bool,
    pub forced_exception_code: Option<u8>,
}

impl BehaviorConfig {
    pub fn response_delay(&self) -> Duration {
        Duration::from_millis(self.response_delay_ms)
    }
}
```

- [ ] **Step 3: Write failing runtime test**

Write `crates/simulation-engine/src/runtime.rs`:

```rust
use crate::{behavior::BehaviorConfig, model::SlaveConfig};
use modbus_core::registers::RegisterStore;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct SlaveRuntime {
    pub config: SlaveConfig,
    pub behavior: BehaviorConfig,
    pub store: RegisterStore,
}

#[derive(Debug, Default)]
pub struct SimulationRuntime {
    slaves: Vec<SlaveRuntime>,
}

impl SimulationRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_slave(&mut self, _config: SlaveConfig) -> Uuid {
        Uuid::nil()
    }

    pub fn slave_count(&self) -> usize {
        self.slaves.len()
    }
}

#[cfg(test)]
mod tests {
    use super::SimulationRuntime;
    use crate::model::SlaveConfig;

    #[test]
    fn adds_slave_runtime() {
        let mut runtime = SimulationRuntime::new();
        let id = runtime.add_slave(SlaveConfig::tcp("PLC simulator", 1, 1502));
        assert!(!id.is_nil());
        assert_eq!(runtime.slave_count(), 1);
    }
}
```

- [ ] **Step 4: Run test and verify failure**

Run:

```powershell
cargo test -p simulation-engine adds_slave_runtime
```

Expected: test fails because `add_slave` returns nil and does not push a slave.

- [ ] **Step 5: Implement runtime**

Replace `add_slave` in `crates/simulation-engine/src/runtime.rs`:

```rust
    pub fn add_slave(&mut self, config: SlaveConfig) -> Uuid {
        let id = config.id;
        self.slaves.push(SlaveRuntime {
            config,
            behavior: BehaviorConfig::default(),
            store: RegisterStore::new_full_range(),
        });
        id
    }

    pub fn get_slave_mut(&mut self, id: Uuid) -> Option<&mut SlaveRuntime> {
        self.slaves.iter_mut().find(|slave| slave.config.id == id)
    }
```

The resulting `impl SimulationRuntime` contains `new`, `add_slave`, `get_slave_mut`, and `slave_count`.

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test -p simulation-engine
```

Expected: all `simulation-engine` tests pass.

- [ ] **Step 7: Commit**

Run:

```powershell
git add Cargo.toml crates/simulation-engine
git commit -m "feat: add simulation runtime model"
```

Expected: commit succeeds.

---

## Task 6: Implement `.mbsim` Project Format

**Files:**

- Create: `crates/project-format/Cargo.toml`
- Create: `crates/project-format/src/lib.rs`
- Create: `crates/project-format/src/schema.rs`
- Create: `crates/project-format/src/package.rs`
- Create: `tests/fixtures/basic-project.mbsim`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
  "crates/project-format",
]
```

Write `crates/project-format/Cargo.toml`:

```toml
[package]
name = "project-format"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
anyhow.workspace = true
serde.workspace = true
serde_json.workspace = true
simulation-engine = { path = "../simulation-engine" }
uuid.workspace = true
zip.workspace = true
```

- [ ] **Step 2: Define schema**

Write `crates/project-format/src/lib.rs`:

```rust
pub mod package;
pub mod schema;
```

Write `crates/project-format/src/schema.rs`:

```rust
use serde::{Deserialize, Serialize};
use simulation_engine::model::SlaveConfig;

pub const CURRENT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub schema_version: u32,
    pub name: String,
    pub slaves: Vec<SlaveConfig>,
}

impl ProjectFile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            name: name.into(),
            slaves: Vec::new(),
        }
    }
}
```

- [ ] **Step 3: Write failing package roundtrip test**

Write `crates/project-format/src/package.rs`:

```rust
use crate::schema::ProjectFile;
use anyhow::Result;
use std::io::{Read, Seek, Write};

pub fn write_project<W: Write + Seek>(_writer: W, _project: &ProjectFile) -> Result<()> {
    Ok(())
}

pub fn read_project<R: Read + Seek>(_reader: R) -> Result<ProjectFile> {
    Ok(ProjectFile::new("incomplete reader"))
}

#[cfg(test)]
mod tests {
    use super::{read_project, write_project};
    use crate::schema::ProjectFile;
    use simulation_engine::model::SlaveConfig;
    use std::io::Cursor;

    #[test]
    fn roundtrips_mbsim_package() {
        let mut project = ProjectFile::new("Factory bench");
        project.slaves.push(SlaveConfig::tcp("Slave A", 1, 1502));

        let mut bytes = Cursor::new(Vec::new());
        write_project(&mut bytes, &project).unwrap();
        bytes.set_position(0);
        let loaded = read_project(bytes).unwrap();

        assert_eq!(loaded.name, "Factory bench");
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.slaves.len(), 1);
        assert_eq!(loaded.slaves[0].name, "Slave A");
    }
}
```

- [ ] **Step 4: Run test and verify failure**

Run:

```powershell
cargo test -p project-format roundtrips_mbsim_package
```

Expected: test fails because `read_project` returns `"incomplete reader"`.

- [ ] **Step 5: Implement zip package**

Replace `crates/project-format/src/package.rs`:

```rust
use crate::schema::ProjectFile;
use anyhow::{Context, Result};
use std::io::{Read, Seek, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

pub fn write_project<W: Write + Seek>(writer: W, project: &ProjectFile) -> Result<()> {
    let mut zip = ZipWriter::new(writer);
    let options = SimpleFileOptions::default();
    let json = serde_json::to_vec_pretty(project).context("serialize project.json")?;
    zip.start_file("project.json", options).context("start project.json")?;
    zip.write_all(&json).context("write project.json")?;
    zip.add_directory("rules/", options).context("add rules directory")?;
    zip.add_directory("scripts/", options).context("add scripts directory")?;
    zip.finish().context("finish .mbsim package")?;
    Ok(())
}

pub fn read_project<R: Read + Seek>(reader: R) -> Result<ProjectFile> {
    let mut zip = ZipArchive::new(reader).context("open .mbsim zip")?;
    let mut project_json = zip.by_name("project.json").context("project.json missing")?;
    let mut json = String::new();
    project_json.read_to_string(&mut json).context("read project.json")?;
    let project = serde_json::from_str(&json).context("parse project.json")?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::{read_project, write_project};
    use crate::schema::ProjectFile;
    use simulation_engine::model::SlaveConfig;
    use std::io::Cursor;

    #[test]
    fn roundtrips_mbsim_package() {
        let mut project = ProjectFile::new("Factory bench");
        project.slaves.push(SlaveConfig::tcp("Slave A", 1, 1502));

        let mut bytes = Cursor::new(Vec::new());
        write_project(&mut bytes, &project).unwrap();
        bytes.set_position(0);
        let loaded = read_project(bytes).unwrap();

        assert_eq!(loaded.name, "Factory bench");
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.slaves.len(), 1);
        assert_eq!(loaded.slaves[0].name, "Slave A");
    }
}
```

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test -p project-format
```

Expected: all `project-format` tests pass.

- [ ] **Step 7: Commit**

Run:

```powershell
git add Cargo.toml crates/project-format
git commit -m "feat: add mbsim project package format"
```

Expected: commit succeeds.

---

## Task 7: Implement Modbus TCP Transport

**Files:**

- Create: `crates/transport-tcp/Cargo.toml`
- Create: `crates/transport-tcp/src/lib.rs`
- Create: `crates/transport-tcp/src/server.rs`
- Modify: `crates/modbus-core/src/functions.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
  "crates/project-format",
  "crates/transport-tcp",
]
```

Write `crates/transport-tcp/Cargo.toml`:

```toml
[package]
name = "transport-tcp"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
anyhow.workspace = true
modbus-core = { path = "../modbus-core" }
simulation-engine = { path = "../simulation-engine" }
tokio.workspace = true
```

- [ ] **Step 2: Add PDU response helper test**

Extend `crates/modbus-core/src/functions.rs` with a test for holding-register PDU:

```rust
pub fn handle_pdu(_store: &mut RegisterStore, _pdu: &[u8]) -> Vec<u8> {
    Vec::new()
}

#[cfg(test)]
mod pdu_tests {
    use super::handle_pdu;
    use crate::{registers::RegisterStore, types::DataArea};

    #[test]
    fn handles_read_holding_registers_pdu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 0, 0x1234);
        let response = handle_pdu(&mut store, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        assert_eq!(response, vec![0x03, 0x02, 0x12, 0x34]);
    }
}
```

- [ ] **Step 3: Run test and verify failure**

Run:

```powershell
cargo test -p modbus-core handles_read_holding_registers_pdu
```

Expected: test fails because `handle_pdu` returns an empty vector.

- [ ] **Step 4: Implement PDU helper**

Replace `handle_pdu` in `crates/modbus-core/src/functions.rs`:

```rust
pub fn handle_pdu(store: &mut RegisterStore, pdu: &[u8]) -> Vec<u8> {
    if pdu.len() < 5 {
        return vec![pdu.first().copied().unwrap_or(0) | 0x80, 0x03];
    }
    match pdu[0] {
        0x03 => {
            let start = u16::from_be_bytes([pdu[1], pdu[2]]);
            let quantity = u16::from_be_bytes([pdu[3], pdu[4]]);
            let values = read_holding_registers(store, start, quantity);
            let mut response = Vec::with_capacity(2 + values.len() * 2);
            response.push(0x03);
            response.push((values.len() * 2) as u8);
            for value in values {
                response.extend_from_slice(&value.to_be_bytes());
            }
            response
        }
        0x06 => {
            let address = u16::from_be_bytes([pdu[1], pdu[2]]);
            let value = u16::from_be_bytes([pdu[3], pdu[4]]);
            if write_single_register(store, address, value) {
                pdu[..5].to_vec()
            } else {
                vec![0x86, 0x02]
            }
        }
        function => vec![function | 0x80, 0x01],
    }
}
```

- [ ] **Step 5: Create TCP server skeleton**

Write `crates/transport-tcp/src/lib.rs`:

```rust
pub mod server;
```

Write `crates/transport-tcp/src/server.rs`:

```rust
use anyhow::Result;
use modbus_core::{frame::mbap::parse_mbap, functions::handle_pdu, registers::RegisterStore};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};

pub async fn run_tcp_slave(bind: &str, mut store: RegisterStore) -> Result<()> {
    let listener = TcpListener::bind(bind).await?;
    loop {
        let (mut socket, _) = listener.accept().await?;
        let mut local_store = store.clone();
        tokio::spawn(async move {
            let mut buf = [0u8; 260];
            loop {
                let Ok(n) = socket.read(&mut buf).await else { break; };
                if n == 0 {
                    break;
                }
                let Ok(frame) = parse_mbap(&buf[..n]) else { break; };
                let response_pdu = handle_pdu(&mut local_store, &frame.pdu);
                let length = (response_pdu.len() + 1) as u16;
                let mut response = Vec::with_capacity(7 + response_pdu.len());
                response.extend_from_slice(&frame.transaction_id.to_be_bytes());
                response.extend_from_slice(&0u16.to_be_bytes());
                response.extend_from_slice(&length.to_be_bytes());
                response.push(frame.unit_id);
                response.extend_from_slice(&response_pdu);
                if socket.write_all(&response).await.is_err() {
                    break;
                }
            }
        });
    }
}
```

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test -p modbus-core
cargo check -p transport-tcp
```

Expected: core tests pass and TCP crate checks successfully.

- [ ] **Step 7: Commit**

Run:

```powershell
git add Cargo.toml crates/modbus-core crates/transport-tcp
git commit -m "feat: add Modbus TCP transport"
```

Expected: commit succeeds.

---

## Task 8: Implement RTU Transport Skeleton

**Files:**

- Create: `crates/transport-serial/Cargo.toml`
- Create: `crates/transport-serial/src/lib.rs`
- Create: `crates/transport-serial/src/server.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
  "crates/project-format",
  "crates/transport-tcp",
  "crates/transport-serial",
]
```

Write `crates/transport-serial/Cargo.toml`:

```toml
[package]
name = "transport-serial"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
anyhow.workspace = true
modbus-core = { path = "../modbus-core" }
serialport.workspace = true
simulation-engine = { path = "../simulation-engine" }
```

- [ ] **Step 2: Create serial server with testable frame handler**

Write `crates/transport-serial/src/lib.rs`:

```rust
pub mod server;
```

Write `crates/transport-serial/src/server.rs`:

```rust
use anyhow::Result;
use modbus_core::{
    frame::rtu::{build_rtu, parse_rtu},
    functions::handle_pdu,
    registers::RegisterStore,
};
use std::{io::{Read, Write}, time::Duration};

pub fn handle_rtu_request(store: &mut RegisterStore, request: &[u8]) -> Result<Vec<u8>> {
    let frame = parse_rtu(request)?;
    let response_pdu = handle_pdu(store, &frame.pdu);
    Ok(build_rtu(frame.unit_id, &response_pdu))
}

pub fn run_rtu_slave(port_name: &str, baud_rate: u32, mut store: RegisterStore) -> Result<()> {
    let mut port = serialport::new(port_name, baud_rate)
        .timeout(Duration::from_millis(100))
        .open()?;
    let mut buf = [0u8; 256];
    loop {
        let n = match port.read(&mut buf) {
            Ok(0) => continue,
            Ok(n) => n,
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => continue,
            Err(error) => return Err(error.into()),
        };
        let response = handle_rtu_request(&mut store, &buf[..n])?;
        port.write_all(&response)?;
    }
}

#[cfg(test)]
mod tests {
    use super::handle_rtu_request;
    use modbus_core::{
        frame::rtu::build_rtu,
        registers::RegisterStore,
        types::DataArea,
    };

    #[test]
    fn handles_read_holding_registers_over_rtu() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 0, 0x1234);
        let request = build_rtu(1, &[0x03, 0x00, 0x00, 0x00, 0x01]);
        let response = handle_rtu_request(&mut store, &request).unwrap();
        let parsed = modbus_core::frame::rtu::parse_rtu(&response).unwrap();
        assert_eq!(parsed.unit_id, 1);
        assert_eq!(parsed.pdu, vec![0x03, 0x02, 0x12, 0x34]);
    }
}
```

- [ ] **Step 3: Run tests**

Run:

```powershell
cargo test -p transport-serial
```

Expected: serial transport unit test passes.

- [ ] **Step 4: Commit**

Run:

```powershell
git add Cargo.toml crates/transport-serial
git commit -m "feat: add Modbus RTU transport skeleton"
```

Expected: commit succeeds.

---

## Task 9: Add Tauri Shell and Backend Commands

**Files:**

- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/state.rs`
- Create: `src-tauri/src/commands.rs`
- Create: `src-tauri/src/events.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create Tauri manifest and config**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
  "crates/project-format",
  "crates/transport-tcp",
  "crates/transport-serial",
  "src-tauri",
]
```

Write `src-tauri/Cargo.toml`:

```toml
[package]
name = "modbus-slave-simulator-shell"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
anyhow.workspace = true
project-format = { path = "../crates/project-format" }
serde.workspace = true
serde_json.workspace = true
simulation-engine = { path = "../crates/simulation-engine" }
tauri = { version = "2", features = [] }
thiserror.workspace = true
tokio.workspace = true
uuid.workspace = true
```

Write `src-tauri/build.rs`:

```rust
fn main() {
    tauri_build::build();
}
```

Write `src-tauri/tauri.conf.json`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Modbus Slave Simulator",
  "version": "0.1.0",
  "identifier": "dev.modbus-slave-simulator.app",
  "build": {
    "beforeDevCommand": "pnpm dev",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "pnpm build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "title": "Modbus Slave Simulator",
        "width": 1280,
        "height": 820,
        "minWidth": 1024,
        "minHeight": 700
      }
    ]
  }
}
```

- [ ] **Step 2: Create managed state and commands**

Write `src-tauri/src/state.rs`:

```rust
use simulation_engine::runtime::SimulationRuntime;
use std::sync::Mutex;

pub struct AppState {
    pub runtime: Mutex<SimulationRuntime>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            runtime: Mutex::new(SimulationRuntime::new()),
        }
    }
}
```

Write `src-tauri/src/commands.rs`:

```rust
use crate::state::AppState;
use simulation_engine::model::SlaveConfig;
use tauri::State;

#[tauri::command]
pub fn create_tcp_slave(state: State<'_, AppState>, name: String, unit_id: u8, port: u16) -> Result<String, String> {
    let mut runtime = state.runtime.lock().map_err(|_| "runtime lock poisoned".to_string())?;
    let id = runtime.add_slave(SlaveConfig::tcp(name, unit_id, port));
    Ok(id.to_string())
}

#[tauri::command]
pub fn get_slave_count(state: State<'_, AppState>) -> Result<usize, String> {
    let runtime = state.runtime.lock().map_err(|_| "runtime lock poisoned".to_string())?;
    Ok(runtime.slave_count())
}
```

Write `src-tauri/src/events.rs`:

```rust
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct UiEvent {
    pub kind: String,
    pub message: String,
}
```

Write `src-tauri/src/main.rs`:

```rust
mod commands;
mod events;
mod state;

use state::AppState;

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::create_tcp_slave,
            commands::get_slave_count,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: Run backend checks**

Run:

```powershell
cargo check -p modbus-slave-simulator-shell
```

Expected: Tauri shell checks successfully.

- [ ] **Step 4: Commit**

Run:

```powershell
git add Cargo.toml src-tauri
git commit -m "feat: add Tauri shell commands"
```

Expected: commit succeeds.

---

## Task 10: Build React Workbench Shell

**Files:**

- Create: `index.html`
- Create: `tsconfig.json`
- Create: `vite.config.ts`
- Create: `src/main.tsx`
- Create: `src/App.tsx`
- Create: `src/styles.css`
- Create: `src/api/client.ts`
- Create: `src/api/types.ts`
- Create: `src/components/workbench/Workbench.tsx`
- Create: `src/components/workbench/Sidebar.tsx`
- Create: `src/components/workbench/Toolbar.tsx`

- [ ] **Step 1: Create frontend config**

Write `index.html`:

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Modbus Slave Simulator</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

Write `tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "useDefineForClassFields": true,
    "lib": ["DOM", "DOM.Iterable", "ES2022"],
    "allowJs": false,
    "skipLibCheck": true,
    "esModuleInterop": true,
    "allowSyntheticDefaultImports": true,
    "strict": true,
    "forceConsistentCasingInFileNames": true,
    "module": "ESNext",
    "moduleResolution": "Node",
    "resolveJsonModule": true,
    "isolatedModules": true,
    "noEmit": true,
    "jsx": "react-jsx"
  },
  "include": ["src"],
  "references": []
}
```

Write `vite.config.ts`:

```ts
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
});
```

- [ ] **Step 2: Create app shell**

Write `src/main.tsx`:

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { App } from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
```

Write `src/App.tsx`:

```tsx
import { Workbench } from "./components/workbench/Workbench";

export function App() {
  return <Workbench />;
}
```

Write `src/components/workbench/Workbench.tsx`:

```tsx
import { Sidebar } from "./Sidebar";
import { Toolbar } from "./Toolbar";

export function Workbench() {
  return (
    <main className="app-shell">
      <Toolbar />
      <div className="workbench">
        <Sidebar />
        <section className="main-pane">
          <div className="tab-strip">
            <button className="tab active">Slave 1</button>
            <button className="tab">+</button>
          </div>
          <div className="register-empty-state">Register grid loads after the first slave is selected.</div>
        </section>
        <aside className="inspector-pane">Inspector</aside>
      </div>
      <section className="log-pane">Traffic log</section>
    </main>
  );
}
```

Write `src/components/workbench/Toolbar.tsx`:

```tsx
import { FolderOpen, Play, Plus, Save, Square } from "lucide-react";

export function Toolbar() {
  return (
    <header className="toolbar">
      <button title="New slave"><Plus size={18} /></button>
      <button title="Open project"><FolderOpen size={18} /></button>
      <button title="Save project"><Save size={18} /></button>
      <span className="toolbar-divider" />
      <button title="Start selected slave"><Play size={18} /></button>
      <button title="Stop selected slave"><Square size={18} /></button>
    </header>
  );
}
```

Write `src/components/workbench/Sidebar.tsx`:

```tsx
export function Sidebar() {
  return (
    <aside className="sidebar">
      <div className="sidebar-title">Project</div>
      <button className="slave-item active">TCP Slave · 127.0.0.1:1502</button>
      <button className="slave-item">RTU Slave · COM1</button>
    </aside>
  );
}
```

Write `src/styles.css`:

```css
:root {
  font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  color: #16202a;
  background: #f4f7fa;
}

* {
  box-sizing: border-box;
}

body {
  margin: 0;
}

button {
  border: 1px solid #cdd7e1;
  background: #ffffff;
  color: #16202a;
  border-radius: 6px;
  height: 32px;
  min-width: 32px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.app-shell {
  min-height: 100vh;
  display: grid;
  grid-template-rows: 44px 1fr 180px;
}

.toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  padding: 6px 10px;
  border-bottom: 1px solid #d8e1ea;
  background: #edf3f8;
}

.toolbar-divider {
  width: 1px;
  height: 24px;
  background: #c6d3df;
  margin: 0 2px;
}

.workbench {
  display: grid;
  grid-template-columns: 260px minmax(0, 1fr) 300px;
  min-height: 0;
}

.sidebar,
.inspector-pane,
.log-pane {
  border-color: #d8e1ea;
  background: #ffffff;
}

.sidebar {
  border-right: 1px solid #d8e1ea;
  padding: 12px;
}

.sidebar-title {
  font-size: 12px;
  font-weight: 700;
  text-transform: uppercase;
  color: #5f7081;
  margin-bottom: 10px;
}

.slave-item {
  width: 100%;
  justify-content: flex-start;
  margin-bottom: 8px;
  padding: 0 10px;
}

.slave-item.active {
  border-color: #3178c6;
  background: #eaf3ff;
}

.main-pane {
  min-width: 0;
  display: grid;
  grid-template-rows: 42px 1fr;
  background: #f8fafc;
}

.tab-strip {
  display: flex;
  gap: 6px;
  align-items: center;
  padding: 6px 8px;
  border-bottom: 1px solid #d8e1ea;
}

.tab.active {
  border-color: #3178c6;
  background: #ffffff;
}

.register-empty-state {
  display: grid;
  place-items: center;
  color: #5f7081;
}

.inspector-pane {
  border-left: 1px solid #d8e1ea;
  padding: 12px;
}

.log-pane {
  border-top: 1px solid #d8e1ea;
  padding: 12px;
}
```

- [ ] **Step 3: Run frontend tests/build**

Run:

```powershell
pnpm build
```

Expected: TypeScript and Vite build succeed.

- [ ] **Step 4: Commit**

Run:

```powershell
git add index.html tsconfig.json vite.config.ts src package.json
git commit -m "feat: add Workbench UI shell"
```

Expected: commit succeeds.

---

## Task 11: Add Register Grid, Inspector, and Formatting Helpers

**Files:**

- Create: `src/domain/formatting.ts`
- Create: `src/domain/addressing.ts`
- Create: `src/components/registers/RegisterGrid.tsx`
- Create: `src/components/registers/RegisterInspector.tsx`
- Modify: `src/components/workbench/Workbench.tsx`
- Create: `src/domain/formatting.test.ts`

- [ ] **Step 1: Write formatting tests**

Write `src/domain/formatting.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { formatRegisterValue } from "./formatting";

describe("formatRegisterValue", () => {
  it("formats uint16", () => {
    expect(formatRegisterValue([65535], "uint16")).toBe("65535");
  });

  it("formats int16", () => {
    expect(formatRegisterValue([65535], "int16")).toBe("-1");
  });

  it("formats hex", () => {
    expect(formatRegisterValue([4660], "hex")).toBe("0x1234");
  });
});
```

- [ ] **Step 2: Run test and verify failure**

Run:

```powershell
pnpm test src/domain/formatting.test.ts
```

Expected: test fails because `formatting.ts` does not exist.

- [ ] **Step 3: Implement formatting helper**

Write `src/domain/formatting.ts`:

```ts
export type ValueFormat = "uint16" | "int16" | "uint32" | "int32" | "float32" | "float64" | "hex" | "binary" | "string";

export function formatRegisterValue(registers: number[], format: ValueFormat): string {
  const first = registers[0] ?? 0;
  switch (format) {
    case "uint16":
      return String(first & 0xffff);
    case "int16": {
      const value = first & 0xffff;
      return String(value > 0x7fff ? value - 0x10000 : value);
    }
    case "hex":
      return `0x${(first & 0xffff).toString(16).padStart(4, "0").toUpperCase()}`;
    case "binary":
      return `0b${(first & 0xffff).toString(2).padStart(16, "0")}`;
    case "uint32":
    case "int32":
    case "float32":
    case "float64":
    case "string":
      return registers.map((value) => (value & 0xffff).toString(16).padStart(4, "0")).join(" ");
  }
}
```

Write `src/domain/addressing.ts`:

```ts
export type AddressBase = "zero" | "one";

export function displayAddress(protocolAddress: number, base: AddressBase): number {
  return base === "one" ? protocolAddress + 1 : protocolAddress;
}

export function protocolAddress(displayedAddress: number, base: AddressBase): number {
  return base === "one" ? displayedAddress - 1 : displayedAddress;
}
```

- [ ] **Step 4: Create register UI**

Write `src/components/registers/RegisterGrid.tsx`:

```tsx
import { formatRegisterValue } from "../../domain/formatting";

const rows = Array.from({ length: 64 }, (_, address) => ({
  address,
  value: address === 0 ? 4660 : 0,
  note: address === 0 ? "Sample value" : "",
}));

export function RegisterGrid() {
  return (
    <div className="register-grid">
      <div className="register-grid-header">
        <span>Address</span>
        <span>Raw</span>
        <span>Value</span>
        <span>Note</span>
      </div>
      {rows.map((row) => (
        <div className="register-grid-row" key={row.address}>
          <span>{row.address}</span>
          <span>{row.value}</span>
          <span>{formatRegisterValue([row.value], "hex")}</span>
          <span>{row.note}</span>
        </div>
      ))}
    </div>
  );
}
```

Write `src/components/registers/RegisterInspector.tsx`:

```tsx
export function RegisterInspector() {
  return (
    <aside className="inspector-pane">
      <h2>Inspector</h2>
      <label>
        Format
        <select defaultValue="hex">
          <option value="uint16">uint16</option>
          <option value="int16">int16</option>
          <option value="hex">hex</option>
          <option value="binary">binary</option>
        </select>
      </label>
      <label>
        Address base
        <select defaultValue="zero">
          <option value="zero">0-based</option>
          <option value="one">1-based</option>
        </select>
      </label>
    </aside>
  );
}
```

Modify `src/components/workbench/Workbench.tsx`:

```tsx
import { RegisterGrid } from "../registers/RegisterGrid";
import { RegisterInspector } from "../registers/RegisterInspector";
import { Sidebar } from "./Sidebar";
import { Toolbar } from "./Toolbar";

export function Workbench() {
  return (
    <main className="app-shell">
      <Toolbar />
      <div className="workbench">
        <Sidebar />
        <section className="main-pane">
          <div className="tab-strip">
            <button className="tab active">Slave 1</button>
            <button className="tab">+</button>
          </div>
          <RegisterGrid />
        </section>
        <RegisterInspector />
      </div>
      <section className="log-pane">Traffic log</section>
    </main>
  );
}
```

Append CSS:

```css
.register-grid {
  overflow: auto;
  font-variant-numeric: tabular-nums;
}

.register-grid-header,
.register-grid-row {
  display: grid;
  grid-template-columns: 100px 120px 160px minmax(180px, 1fr);
  min-height: 32px;
  align-items: center;
  border-bottom: 1px solid #e4ebf2;
  padding: 0 12px;
}

.register-grid-header {
  position: sticky;
  top: 0;
  background: #eef4f9;
  font-size: 12px;
  font-weight: 700;
  color: #5f7081;
  text-transform: uppercase;
}

.inspector-pane h2 {
  font-size: 16px;
  margin: 0 0 16px;
}

.inspector-pane label {
  display: grid;
  gap: 6px;
  margin-bottom: 12px;
  font-size: 13px;
}

.inspector-pane select {
  height: 32px;
}
```

- [ ] **Step 5: Run tests and build**

Run:

```powershell
pnpm test src/domain/formatting.test.ts
pnpm build
```

Expected: tests and build pass.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src
git commit -m "feat: add register grid and inspector"
```

Expected: commit succeeds.

---

## Task 12: Add Traffic Log Pipeline

**Files:**

- Create: `src/components/logs/TrafficLog.tsx`
- Modify: `src/components/workbench/Workbench.tsx`
- Modify: `src/styles.css`
- Modify: `crates/simulation-engine/src/events.rs`

- [ ] **Step 1: Add UI traffic log component**

Write `src/components/logs/TrafficLog.tsx`:

```tsx
type TrafficRow = {
  id: string;
  at: string;
  slave: string;
  unitId: number;
  functionCode: string;
  status: "OK" | "Exception" | "Transport";
  elapsedMs: number;
};

const sampleRows: TrafficRow[] = [
  {
    id: "sample-1",
    at: "12:00:00.120",
    slave: "TCP Slave",
    unitId: 1,
    functionCode: "03",
    status: "OK",
    elapsedMs: 2,
  },
];

export function TrafficLog() {
  return (
    <section className="traffic-log">
      <div className="traffic-log-toolbar">
        <strong>Traffic</strong>
        <input aria-label="Filter traffic by function, address, or status" />
      </div>
      <div className="traffic-log-table">
        {sampleRows.map((row) => (
          <div className="traffic-log-row" key={row.id}>
            <span>{row.at}</span>
            <span>{row.slave}</span>
            <span>{row.unitId}</span>
            <span>{row.functionCode}</span>
            <span>{row.status}</span>
            <span>{row.elapsedMs} ms</span>
          </div>
        ))}
      </div>
    </section>
  );
}
```

Modify `src/components/workbench/Workbench.tsx` to import and render `TrafficLog`:

```tsx
import { TrafficLog } from "../logs/TrafficLog";
```

Replace the bottom panel:

```tsx
      <TrafficLog />
```

Append CSS:

```css
.traffic-log {
  border-top: 1px solid #d8e1ea;
  background: #ffffff;
  overflow: hidden;
  display: grid;
  grid-template-rows: 40px 1fr;
}

.traffic-log-toolbar {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 12px;
  border-bottom: 1px solid #e4ebf2;
}

.traffic-log-toolbar input {
  height: 28px;
  min-width: 280px;
}

.traffic-log-row {
  display: grid;
  grid-template-columns: 120px 160px 80px 120px 120px 100px;
  min-height: 30px;
  align-items: center;
  padding: 0 12px;
  border-bottom: 1px solid #eef3f7;
  font-variant-numeric: tabular-nums;
}
```

- [ ] **Step 2: Build UI**

Run:

```powershell
pnpm build
```

Expected: build passes.

- [ ] **Step 3: Commit**

Run:

```powershell
git add src
git commit -m "feat: add traffic log panel"
```

Expected: commit succeeds.

---

## Task 13: Add CSV/JSON Import Helper

**Files:**

- Create: `crates/project-format/src/import.rs`
- Modify: `crates/project-format/src/lib.rs`
- Create: `src/components/import/ImportDialog.tsx`
- Modify: `src/components/workbench/Toolbar.tsx`

- [ ] **Step 1: Write import parser test**

Add to `crates/project-format/src/lib.rs`:

```rust
pub mod import;
```

Write `crates/project-format/src/import.rs`:

```rust
use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedRegister {
    pub address: u16,
    pub value: u16,
    pub note: String,
}

pub fn parse_simple_csv(_csv: &str) -> Result<Vec<ImportedRegister>> {
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::parse_simple_csv;

    #[test]
    fn parses_address_value_note_csv() {
        let rows = parse_simple_csv("address,value,note\n0,1234,temperature\n").unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].address, 0);
        assert_eq!(rows[0].value, 1234);
        assert_eq!(rows[0].note, "temperature");
    }
}
```

- [ ] **Step 2: Run test and verify failure**

Run:

```powershell
cargo test -p project-format parses_address_value_note_csv
```

Expected: test fails because parser returns no rows.

- [ ] **Step 3: Implement CSV parser**

Replace `parse_simple_csv`:

```rust
pub fn parse_simple_csv(csv: &str) -> Result<Vec<ImportedRegister>> {
    let mut rows = Vec::new();
    for line in csv.lines().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split(',').collect();
        if parts.len() < 2 {
            anyhow::bail!("CSV row must include address and value: {line}");
        }
        rows.push(ImportedRegister {
            address: parts[0].trim().parse()?,
            value: parts[1].trim().parse()?,
            note: parts.get(2).map(|value| value.trim().to_string()).unwrap_or_default(),
        });
    }
    Ok(rows)
}
```

- [ ] **Step 4: Add import dialog shell**

Write `src/components/import/ImportDialog.tsx`:

```tsx
export function ImportDialog() {
  return (
    <dialog className="import-dialog">
      <h2>Import registers</h2>
      <p>Select CSV or JSON, then map columns to address, value, format, access, and notes.</p>
      <button>Choose file</button>
    </dialog>
  );
}
```

Add an import button to `src/components/workbench/Toolbar.tsx`:

```tsx
import { FileInput } from "lucide-react";
```

Add inside toolbar:

```tsx
<button title="Import registers"><FileInput size={18} /></button>
```

- [ ] **Step 5: Run tests and build**

Run:

```powershell
cargo test -p project-format
pnpm build
```

Expected: parser tests and frontend build pass.

- [ ] **Step 6: Commit**

Run:

```powershell
git add crates/project-format src
git commit -m "feat: add import helper foundation"
```

Expected: commit succeeds.

---

## Task 14: Add Automation Rules and Isolated JavaScript Host

**Files:**

- Create: `crates/automation/Cargo.toml`
- Create: `crates/automation/src/lib.rs`
- Create: `crates/automation/src/rules.rs`
- Create: `crates/automation/src/js_host.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Create crate manifest**

Update root `Cargo.toml` workspace members:

```toml
members = [
  "crates/modbus-core",
  "crates/simulation-engine",
  "crates/project-format",
  "crates/transport-tcp",
  "crates/transport-serial",
  "crates/automation",
  "src-tauri",
]
```

Write `crates/automation/Cargo.toml`:

```toml
[package]
name = "automation"
version = "0.1.0"
edition.workspace = true
license.workspace = true

[dependencies]
anyhow.workspace = true
modbus-core = { path = "../modbus-core" }
boa_engine.workspace = true
serde.workspace = true
thiserror.workspace = true
```

- [ ] **Step 2: Implement rule model with test**

Write `crates/automation/src/lib.rs`:

```rust
pub mod js_host;
pub mod rules;
```

Write `crates/automation/src/rules.rs`:

```rust
use modbus_core::{registers::RegisterStore, types::DataArea};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Rule {
    IncrementHoldingRegister { address: u16, step: u16 },
}

pub fn apply_rule(store: &mut RegisterStore, rule: &Rule) {
    match rule {
        Rule::IncrementHoldingRegister { address, step } => {
            let current = store.read_register(DataArea::HoldingRegisters, *address).unwrap_or(0);
            let next = current.wrapping_add(*step);
            store.write_register(DataArea::HoldingRegisters, *address, next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{apply_rule, Rule};
    use modbus_core::{registers::RegisterStore, types::DataArea};

    #[test]
    fn increments_holding_register() {
        let mut store = RegisterStore::new_full_range();
        store.write_register(DataArea::HoldingRegisters, 3, 10);
        apply_rule(&mut store, &Rule::IncrementHoldingRegister { address: 3, step: 2 });
        assert_eq!(store.read_register(DataArea::HoldingRegisters, 3), Some(12));
    }
}
```

- [ ] **Step 3: Add JS host with narrow API proof**

Write `crates/automation/src/js_host.rs`:

```rust
use anyhow::Result;
use boa_engine::{Context, Source};

pub fn run_expression(script: &str) -> Result<String> {
    let mut context = Context::default();
    let value = context
        .eval(Source::from_bytes(script))
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    Ok(value.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::run_expression;

    #[test]
    fn runs_small_script_expression() {
        let value = run_expression("1 + 2").unwrap();
        assert!(value.contains("3"));
    }
}
```

- [ ] **Step 4: Run tests**

Run:

```powershell
cargo test -p automation
```

Expected: automation tests pass.

- [ ] **Step 5: Commit**

Run:

```powershell
git add Cargo.toml crates/automation
git commit -m "feat: add automation rule foundation"
```

Expected: commit succeeds.

---

## Task 15: Add Compatibility Function Codes

**Files:**

- Modify: `crates/modbus-core/src/types.rs`
- Modify: `crates/modbus-core/src/functions.rs`

- [ ] **Step 1: Add function code enum variants**

Extend `FunctionCode` in `crates/modbus-core/src/types.rs`:

```rust
    Diagnostics = 0x08,
    GetCommEventCounter = 0x0B,
    ReportServerId = 0x11,
```

Extend `TryFrom<u8>`:

```rust
            0x08 => Ok(Self::Diagnostics),
            0x0B => Ok(Self::GetCommEventCounter),
            0x11 => Ok(Self::ReportServerId),
```

- [ ] **Step 2: Add tests for server ID and unsupported function exceptions**

Append to `crates/modbus-core/src/functions.rs` tests:

```rust
#[test]
fn returns_exception_for_unknown_function() {
    let mut store = RegisterStore::new_full_range();
    let response = handle_pdu(&mut store, &[0x7F, 0x00, 0x00, 0x00, 0x01]);
    assert_eq!(response, vec![0xFF, 0x01]);
}

#[test]
fn returns_report_server_id() {
    let mut store = RegisterStore::new_full_range();
    let response = handle_pdu(&mut store, &[0x11]);
    assert_eq!(response[0], 0x11);
    assert!(response.len() >= 3);
}
```

- [ ] **Step 3: Run test and verify server ID failure**

Run:

```powershell
cargo test -p modbus-core returns_report_server_id
```

Expected: test fails because `0x11` is not handled yet.

- [ ] **Step 4: Implement compatibility handlers**

Add match arms inside `handle_pdu`:

```rust
        0x08 => pdu.to_vec(),
        0x0B => vec![0x0B, 0x00, 0x00, 0x00, 0x00],
        0x11 => {
            let server_id = b"Open Modbus Slave";
            let mut response = Vec::with_capacity(server_id.len() + 3);
            response.push(0x11);
            response.push((server_id.len() + 1) as u8);
            response.push(0xFF);
            response.extend_from_slice(server_id);
            response
        }
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cargo test -p modbus-core
```

Expected: all `modbus-core` tests pass.

- [ ] **Step 6: Commit**

Run:

```powershell
git add crates/modbus-core
git commit -m "feat: add compatibility function codes"
```

Expected: commit succeeds.

---

## Task 16: Add Smoke Tests, Packaging Checks, and Developer Docs

**Files:**

- Create: `docs/development.md`
- Modify: `README.md`
- Create: `.github/workflows/ci.yml`
- Create: `tests/smoke/long-running-tcp.md`

- [ ] **Step 1: Add development documentation**

Write `docs/development.md`:

```markdown
# Development

## Local checks

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

## Run desktop app

```powershell
pnpm tauri dev
```

## Module boundaries

- Protocol behavior belongs in `crates/modbus-core`.
- Runtime slave state belongs in `crates/simulation-engine`.
- TCP and RTU I/O belong in `crates/transport-tcp` and `crates/transport-serial`.
- Project save/load belongs in `crates/project-format`.
- UI state and rendering belong in `src`.
- Tauri commands belong in `src-tauri`.
```

Write `tests/smoke/long-running-tcp.md`:

```markdown
# Long-Running TCP Smoke Test

1. Start the app with `pnpm tauri dev`.
2. Create one TCP slave on `127.0.0.1:1502`.
3. Set holding register `0` to `0x1234`.
4. Use a Modbus client to read holding register `0` every second for at least 30 minutes.
5. Confirm responses remain stable.
6. Confirm traffic log keeps rolling without UI freezes.
7. Confirm memory usage does not grow continuously.
8. Save the project as `.mbsim`.
9. Reopen the project and confirm the slave configuration and register value remain.
```

- [ ] **Step 2: Add CI workflow**

Write `.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
  pull_request:

jobs:
  test:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: pnpm/action-setup@v4
        with:
          version: 10
      - uses: actions/setup-node@v4
        with:
          node-version: 24
          cache: pnpm
      - run: pnpm install --frozen-lockfile
      - run: cargo test --workspace
      - run: pnpm test
      - run: pnpm build
```

- [ ] **Step 3: Update README commands**

Append to `README.md`:

```markdown
## Current status

This project is in active implementation. The first usable milestone targets:

- Modbus TCP read/write holding registers.
- Modbus RTU frame handling.
- Workbench UI shell.
- `.mbsim` save/load.
- Traffic log panel.
```

- [ ] **Step 4: Run full checks**

Run:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

Expected: all checks pass.

- [ ] **Step 5: Commit**

Run:

```powershell
git add docs README.md .github tests
git commit -m "docs: add development and smoke test guidance"
```

Expected: commit succeeds.

---

## Acceptance Criteria

- `cargo test --workspace` passes.
- `pnpm test` passes.
- `pnpm build` passes.
- `cargo check --workspace` passes.
- The app launches with `pnpm tauri dev`.
- The Workbench first screen shows toolbar, sidebar, tabs, register grid, inspector, and traffic log.
- TCP transport can respond to function code `03` and `06` through the core handler path.
- RTU request handler can parse CRC-valid RTU frames and return CRC-valid RTU responses.
- `.mbsim` package roundtrips a project containing at least one TCP slave.
- Import helper parses simple `address,value,note` CSV.
- Automation crate can apply an increment rule and run a tiny JS expression through the isolated host.
- No module violates the boundary rules listed in the File Structure section.

## Spec Coverage Map

- Original open-source app and Apache-2.0: Task 1 and Task 16.
- Tauri + React/TypeScript + Rust: Task 1, Task 9, Task 10.
- Modbus core separation: Task 2, Task 3, Task 4.
- TCP support: Task 7.
- RTU support: Task 4 and Task 8.
- Four data areas and full address range: Task 3.
- Function codes: Task 3, Task 7, Task 15.
- Workbench UI: Task 10, Task 11, Task 12.
- Formatting: Task 11.
- `.mbsim`: Task 6.
- Import helper: Task 13.
- Rules and isolated JS: Task 14.
- Traffic log: Task 5 and Task 12.
- Long-running stability concern: Task 16.
- Module decoupling: File Structure boundary rules and checks in every task.

## Follow-On Plans After This One

Create separate follow-on plans for:

- Full virtualized 65,536-row grid with editable cells and copy/paste.
- Real TCP integration tests using an external Modbus client library.
- Real or virtual serial port RTU integration tests.
- Advanced exception/timeout/disconnect behavior UI.
- Full `.mbsim` migration and recovery flows.
- Device identification editor and diagnostics UI.
- Release packaging for Windows, macOS, and Linux.
