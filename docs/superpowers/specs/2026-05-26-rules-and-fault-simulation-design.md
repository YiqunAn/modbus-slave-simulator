# Rules And Fault Simulation Design

## Goal

Add general-purpose simulation behavior without baking in any single device
domain such as pumps, valves, flow meters, or PLC demo scenarios.

The feature should let users describe how coils and registers change over time
or in response to Modbus activity, and let users simulate communication faults
or Modbus exception responses. The first implementation should be usable from
the UI and saved in `.mbsim` project files. Advanced scripts remain a later
extension point rather than the main workflow.

## Product Principles

- Keep the app a generic Modbus slave simulator, not a fixed device simulator.
- Prefer UI-configured rules for common behavior so non-programmers can use it.
- Allow range mapping and lightweight formulas so HR/IR or coil/register
  linkage does not require repetitive cell-by-cell configuration.
- Keep script support behind a later advanced mode with a narrow sandbox API.
- Make every rule observable in the traffic log when it affects a response,
  value, delay, timeout, or exception.

## Scope

### In Scope

- A rule model that can be stored in `.mbsim` projects.
- UI for creating, editing, enabling, disabling, duplicating, and deleting
  rules.
- Data rules for coils, discrete inputs, input registers, and holding registers.
- Mapping rules for cross-area linkage such as holding registers driving input
  registers.
- Lightweight formula expressions for common transforms.
- Fault rules for response delay, no response, forced Modbus exception, TCP
  disconnect, and RTU CRC corruption.
- Rule import/export as JSON. CSV import remains for point/register maps, not
  full behavior rules.
- Unit tests for rule evaluation and fault decisions.
- Integration tests for Modbus TCP behavior where practical.

### Out Of Scope For This Iteration

- Full JavaScript scripting UI.
- Device-specific templates such as pump or valve workflows.
- Cloud sharing or remote rule repositories.
- Full protocol conformance certification.
- Visual graph editors.

## Rule Types

### Value Rule

Changes one target point or address range.

Supported actions:

- Fixed value.
- Random integer or boolean.
- Increment and decrement with wrap or clamp.
- Toggle boolean or numeric values.
- Sine wave for register values.
- Copy from another point or range.
- Scale and offset from a source value.
- Clamp to a minimum and maximum.

### Mapping Rule

Links a source area/range to a target area/range.

Examples:

- `InputRegister[200..209] = HoldingRegister[100..109]`.
- `InputRegister[20] = HoldingRegister[10] * 10 + 5`.
- `Coil[0] = HoldingRegister[10] > 0`.
- `HoldingRegister[30]` changes 300 ms after `HoldingRegister[20]` is written.

Mapping rules should operate on ranges so users do not need to configure each
address manually. When source and target range lengths differ, the UI should
show validation errors instead of silently truncating values.

### Fault Rule

Changes transport or protocol response behavior.

Supported effects:

- Response delay.
- No response/timeout.
- Forced Modbus exception code.
- Probability-based triggering.
- TCP disconnect after receiving a matching request.
- RTU CRC corruption for matching responses.

Fault matching dimensions:

- Slave ID.
- Transport type.
- Unit ID.
- Function code.
- Data area when known.
- Address range when known.
- Request value for write requests when available.

## Triggers

Rules can be triggered by:

- Periodic timer, such as every `500 ms`.
- On request before response generation.
- On request after response generation.
- On read of matching function/address.
- On write of matching function/address.
- On app start or slave start.

The first UI should expose the common set:

- Every N ms.
- When read.
- When written.
- On slave start.

The internal model can reserve additional trigger kinds for later use.

## Formula Model

The formula field is a lightweight expression, not unrestricted JavaScript.

Allowed variables:

- `source`: current source value.
- `target`: current target value.
- `index`: zero-based index within a range mapping.
- `timeMs`: elapsed milliseconds since the rule started.
- `writeValue`: value from the triggering write request when present.

Allowed helpers:

- `min(a, b)`.
- `max(a, b)`.
- `clamp(value, min, max)`.
- `random(min, max)`.
- `round(value)`.
- Basic arithmetic and comparisons.

The expression evaluator must reject file access, network access, loops, and
arbitrary host calls. Invalid formulas should disable the rule until corrected
and surface an actionable error in the UI.

## UI Design

Add a `Rules` tab or inspector section beside the register workspace.

Rule list columns:

- Enabled.
- Name.
- Type.
- Trigger.
- Target.
- Summary.
- Last run.
- Last error.

Rule editor sections:

- Basic: name, enabled, description.
- Trigger: mode and interval or request matcher.
- Matcher: unit ID, function code, address range, transport.
- Source: optional area/range for mapping and formulas.
- Target: area/range.
- Action: fixed/random/increment/toggle/sine/copy/formula.
- Fault effect: only visible for fault rules.
- Preview: show a plain-language summary and validation errors.

The register grid should display rule badges on addresses affected by rules.
Badges are useful but not required for the first functional release if they
slow down implementation.

## Project Format

Extend `.mbsim` schema with a `rules` collection per project or per slave.

Recommended shape:

```json
{
  "rules": [
    {
      "id": "uuid",
      "name": "Mirror speed to input register",
      "enabled": true,
      "type": "mapping",
      "trigger": { "kind": "onWrite" },
      "match": {
        "unitId": 1,
        "functionCodes": [6, 16],
        "area": "holdingRegisters",
        "start": 10,
        "quantity": 1
      },
      "source": {
        "area": "holdingRegisters",
        "start": 10,
        "quantity": 1
      },
      "target": {
        "area": "inputRegisters",
        "start": 20,
        "quantity": 1
      },
      "action": {
        "kind": "formula",
        "expression": "clamp(source * 10, 0, 65535)"
      }
    }
  ]
}
```

Schema version must be bumped if existing projects cannot load the new shape
without defaults. Older projects should load with an empty rules array.

## Architecture

### `simulation-engine`

Owns rule definitions, validation, scheduling, and value mutation. It should not
know about React components or Tauri dialogs.

New responsibilities:

- Validate rule definitions.
- Evaluate value and mapping rules.
- Decide fault effects for each Modbus request.
- Emit rule events for UI and logs.

### `automation`

Keep as the home for expression evaluation and future scripting primitives.
This crate should expose a narrow evaluator API usable by
`simulation-engine`.

### `modbus-core`

Remain focused on parsing, encoding, register access, function handling, and
exception responses. It should accept already-decided behavior inputs rather
than knowing about UI rules.

### Transports

TCP and serial transports should ask the runtime whether a matching fault rule
applies before sending a response. They should not implement rule matching
themselves.

### Frontend

React owns the rule editor, validation display, and rule import/export controls.
It calls typed Tauri commands instead of directly manipulating engine state.

## Data Flow

1. User creates or imports a rule in the UI.
2. Tauri command validates and stores the rule in runtime state.
3. Periodic rules are scheduled while the slave is running.
4. Request-triggered rules are evaluated during Modbus request handling.
5. Fault rules may delay, drop, corrupt, disconnect, or force an exception.
6. Value changes update the register store.
7. Rule events are sent to the UI and appended to traffic logs when relevant.
8. Project save persists rule definitions with the slave configuration.

## Error Handling

- Invalid rule definitions should be rejected before saving.
- Runtime rule failures should disable only the failing rule, not the slave.
- Formula parse errors should include the rule name and expression position when
  available.
- Fault rules should clearly mark log entries with the triggering rule name.
- Imported rule files should report all validation errors, not only the first.

## Testing

Unit tests:

- Value rule evaluation.
- Range mapping validation.
- Formula evaluator allowlist and rejection behavior.
- Fault rule matcher.
- Probability handling with deterministic seeded randomness.

Integration tests:

- TCP read reflects periodic rule updates.
- TCP write triggers HR to IR mapping.
- Forced exception returns the configured exception response.
- No-response rule produces a transport timeout from a client perspective.

Manual tests:

- RTU virtual serial pair with read, write, delay, timeout, and CRC corruption.
- Save and reopen `.mbsim` with rules.
- Import/export rules JSON.
- Long-running polling with traffic log enabled.

## Release Notes

This should be positioned as generic simulation behavior:

- "Configurable data rules and fault simulation."
- "Useful for exercising Modbus master behavior under changing values and
  communication faults."

Avoid wording that implies copying a specific commercial product.
