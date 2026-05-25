# Modbus Slave Simulator Design

Date: 2026-05-25
Status: Approved for implementation planning
License target: Apache-2.0

## Goal

Build an original, open-source, cross-platform desktop Modbus slave simulator that covers the common workflows of commercial Modbus slave tools without copying their code, assets, proprietary file formats, or UI. The first version should remove the pain of time-limited restarts while staying stable enough for real industrial debugging sessions.

The app will support Modbus TCP and Modbus RTU in the first version. ASCII, UDP, RTU-over-TCP, and RTU-over-UDP are extension targets, not first-version requirements.

## Non-Goals

- No decompilation, binary patching, license bypassing, or reuse of proprietary commercial software assets.
- No clone of the exact commercial UI. The workflow can be familiar, but the interface and code must be original.
- No first-version pressure testing platform for hundreds of slave instances. The architecture should not block that later, but the initial scale target is moderate.
- No direct script access to internal Rust state structs or UI state.
- No Windows-only OLE/VBA automation clone. Cross-platform automation is covered by rules, scripts, CSV/JSON import/export, and a future CLI/API surface.

## Confirmed Decisions

- Platform: cross-platform desktop application.
- Stack: Tauri + React/TypeScript + Rust.
- Protocols for first version: Modbus TCP + Modbus RTU.
- Protocol variants reserved for later: ASCII, UDP, RTU-over-TCP, RTU-over-UDP.
- UI direction: Workbench main layout with multi-slave tabs.
- Project format: `.mbsim`, a zip package with structured internal files.
- Import strategy: own stable project format plus best-effort import helper.
- Automation: rules engine plus optional isolated JavaScript scripting.
- Scale target: 10-50 slave instances, each able to represent the full 0-65535 address range with UI virtualization.
- Value formats: bit, uint16, int16, uint32, int32, float32, float64, hex, binary, string, byte order, and word order options.
- License: Apache-2.0.

## Architecture

The codebase should be modular from the start. Protocol logic, transport, simulation state, automation, project persistence, desktop shell, and UI must communicate through explicit interfaces.

### Modules

`modbus-core`

- Pure Modbus protocol logic.
- Parses normalized requests and returns normalized responses.
- Owns function code handling, exception responses, address validation, value encoding, CRC utilities, and MBAP/RTU frame helpers where appropriate.
- Does not depend on Tauri, React, serial ports, TCP sockets, project files, or scripts.

`transport-tcp`

- Listens for Modbus TCP clients.
- Handles multi-client lifecycle, connection state, MBAP framing, request receive, response send, and transport errors.
- Emits normalized requests to the simulation layer and receives normalized responses back.

`transport-serial`

- Handles Modbus RTU serial settings: port, baud rate, parity, data bits, stop bits, frame timing, and CRC validation.
- Emits normalized requests to the simulation layer.
- Does not know about UI tables or project files.

`simulation-engine`

- Owns slave instances, register spaces, runtime state, read/write policy, and behavior modifiers.
- Applies response delay, disconnect simulation, timeout simulation, forced exception responses, read-only ranges, and automation hooks.
- Provides a thread-safe command/query API to transports and desktop shell.

`automation`

- Provides two automation modes: built-in rules and isolated JavaScript scripts.
- Rules cover periodic value changes, random values, sine/ramp patterns, condition-based writes, and request-triggered changes.
- Scripts run behind a narrow API such as `readRegister`, `writeRegister`, `readCoil`, `writeCoil`, `now`, and `log`.
- Scripts must have timeout limits and no direct access to internal Rust structs, the filesystem, network, or UI.

`project-format`

- Reads and writes `.mbsim` packages.
- Internal package layout:
  - `project.json` for project metadata, slave definitions, register maps, display formats, and behavior settings.
  - `rules/*.json` for automation rules.
  - `scripts/*.js` for optional scripts.
  - `imports/` for original imported files when the user chooses to preserve them.
  - `notes.md` for optional human-readable project notes.
- Provides migration/versioning for future schema updates.

`desktop-shell`

- Tauri command layer, application windows, file dialogs, OS integration, and event streaming to the frontend.
- Bridges UI actions to Rust services with typed commands.
- Does not implement protocol behavior directly.

`ui-app`

- React/TypeScript frontend.
- Displays and edits project data through typed commands and event streams.
- Does not parse Modbus frames or implement protocol decisions.

## Functional Scope

### Supported Data Areas

- Coils.
- Discrete inputs.
- Input registers.
- Holding registers.

Each data area supports the full 0-65535 address range in the runtime model. The UI must virtualize large ranges and load visible rows on demand.

### Function Codes

Required first-version core:

- `01 (0x01)` Read Coils.
- `02 (0x02)` Read Discrete Inputs.
- `03 (0x03)` Read Holding Registers.
- `04 (0x04)` Read Input Registers.
- `05 (0x05)` Write Single Coil.
- `06 (0x06)` Write Single Register.
- `15 (0x0F)` Write Multiple Coils.
- `16 (0x10)` Write Multiple Registers.

First-version compatibility set, implemented after the core handlers are stable:

- `08 (0x08)` Diagnostics, serial line behavior where applicable.
- `11 (0x0B)` Get Comm Event Counter, serial line behavior where applicable.
- `17 (0x11)` Report Server ID, serial line behavior where applicable.
- `22 (0x16)` Mask Write Register.
- `23 (0x17)` Read/Write Multiple Registers.
- `43 / 14 (0x2B / 0x0E)` Read Device Identification with configurable default identity fields.

Unsupported public function codes should produce standard Modbus exception responses rather than crashing or silently ignoring requests.

### Register Editing

The register grid supports:

- Search by address, label, and note.
- Jump to address/range.
- Single-cell edit.
- Multi-cell paste.
- Batch fill constant values.
- Batch increment/decrement.
- CSV import/export.
- Format view switching.
- Read/write access configuration.
- Address base display mode: 0-based or 1-based, while internal protocol addressing remains normalized.
- Notes and labels.

### Value Formatting

Display and edit formats:

- bit.
- uint16 and int16.
- uint32 and int32.
- float32 and float64.
- hex.
- binary.
- string.

Multi-register formats must support byte order and word order selection. Formatting is a UI/data-view concern and must not mutate raw register storage unexpectedly.

Display helpers:

- Linear scaling and offset for engineering units.
- Conditional coloring for selected ranges.
- Small real-time chart for selected addresses or ranges.

### Advanced Behavior

First-version advanced behavior includes:

- Response delay.
- Timeout/no-response simulation.
- Connection close simulation.
- Forced exception response by address range, function code, or condition.
- Read-only regions.
- Periodic automatic value changes.
- Request-triggered automatic value changes.
- Script-bound behavior through isolated JavaScript.
- Broadcast behavior for Unit ID 0 where valid, including no-response serial broadcast semantics.

## UI Design

The first screen is the usable Workbench, not a marketing page.

### Layout

Left sidebar:

- Project tree.
- Slave instances.
- TCP and RTU connection profiles.
- Recent projects.
- Import actions.

Top toolbar:

- New/open/save project.
- Start/stop selected slave.
- Start/stop all.
- Add TCP slave.
- Add RTU slave.
- Import.
- Export.

Main area:

- Tabs for multiple slave instances.
- Segmented control for Coils, Discrete Inputs, Input Registers, Holding Registers.
- Virtualized register table.
- Inline status for running/stopped/error.

Right inspector:

- Selected address/range.
- Value format and byte/word order.
- Scaling and engineering unit display.
- Conditional color rules.
- Access policy.
- Initial value.
- Automation rule binding.
- Script binding.
- Notes and labels.

Bottom panel:

- Live traffic log.
- Filters by slave, connection, Unit ID, function code, address range, exception code, and severity.
- Parsed request/response view.
- Raw hex frame view.
- Timing and error details.
- Optional mini chart panel for selected live values.

### Visual Style

The app should feel like a modern engineering workbench: dense, readable, calm, and fast. Avoid decorative landing-page patterns. Use restrained color, clear hierarchy, compact controls, and stable table dimensions. Prefer icons for common actions and tooltips for less obvious controls.

## Import Helper

The app uses `.mbsim` as the source-of-truth format. The import helper supports:

- CSV register maps.
- JSON register maps.
- Best-effort parsing of exported files from existing Modbus tools when the format is plain and legally safe to parse.
- A mapping preview where the user can assign columns to address, data area, value, type, access, and notes.
- Clear error messages for unsupported or ambiguous files.

The importer should never make `.mbsim` depend on a proprietary format.

## Runtime Data Flow

1. The user creates or opens a `.mbsim` project.
2. `project-format` validates and loads the project model.
3. `simulation-engine` creates slave instances from the model.
4. The user starts TCP and/or RTU transports.
5. `transport-tcp` or `transport-serial` receives a request and converts it into a normalized request.
6. `simulation-engine` applies configured runtime behavior and automation hooks.
7. `modbus-core` validates the request and generates a response or exception.
8. The transport sends the response.
9. Runtime events are published through `desktop-shell` to the UI.
10. The UI updates status, register views, and logs.

## Error Handling

All runtime errors should use structured error types with machine-readable codes and human-readable messages.

Important error classes:

- Port already in use.
- Serial port not found.
- Serial permission denied.
- Invalid serial settings.
- Malformed Modbus TCP frame.
- Invalid RTU CRC.
- Unsupported function code.
- Illegal address.
- Illegal value.
- Automation rule failure.
- Script timeout.
- Script runtime error.
- Project schema mismatch.
- Import mapping failure.

UI error presentation:

- Toast or inline summary for the immediate problem.
- Details panel with raw context where useful.
- Suggested next action.
- Ability to keep other slaves running when one slave fails.

Project recovery:

- Offer read-only open when possible.
- Allow skipping broken scripts.
- Allow exporting a recovered JSON snapshot.

## Testing Strategy

Rust unit tests:

- CRC calculations.
- RTU frame parsing.
- MBAP parsing.
- Function code handlers.
- Exception responses.
- Address bounds.
- Register read/write behavior.
- Byte order and word order conversions.

Rust integration tests:

- Start a TCP slave and use a real Modbus client library to send requests.
- Verify reads, writes, exception responses, and logs.
- Simulate concurrent TCP clients.

RTU tests:

- Use virtual serial port or loopback where available.
- Verify serial settings, RTU framing, CRC, and timeout behavior.
- Keep real-device RTU testing as a manual acceptance checklist.

Frontend tests:

- Register grid editing.
- Virtualized scrolling.
- Format switching.
- Search and range jump.
- Import mapping preview.
- Log filtering.

End-to-end tests:

- Create project.
- Add TCP slave.
- Add RTU slave profile.
- Start slave.
- Send request.
- View log.
- Save `.mbsim`.
- Reopen `.mbsim`.

Long-running smoke test:

- Run a slave for an extended period.
- Send periodic requests.
- Assert no forced restart, memory growth spike, or event stream failure.

## Engineering Constraints

- Keep protocol code UI-independent.
- Keep scripts isolated and optional.
- Keep transport modules independent of register display formatting.
- Use typed interfaces between frontend and backend.
- Keep `.mbsim` schema versioned from the first release.
- Prefer small modules with clear ownership over large cross-cutting files.
- Avoid unrelated refactors during implementation.

## References

- Modbus Organization specifications page: https://www.modbus.org/modbus-specifications
- Modbus Application Protocol Specification V1.1b3, Modbus Organization.
- Modbus over Serial Line Specification and Implementation Guide V1.02, Modbus Organization.
- Modbus Tools Modbus Slave feature page, reviewed only as a workflow reference; implementation and UI remain original: https://www.modbustools.com/modbus_slave.html
