# Rules And Fault Simulation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add generic UI-configurable data rules and fault simulation for Modbus slave endpoints, saved in `.mbsim` projects.

**Architecture:** Rule definitions live in `simulation-engine` and are persisted through `project-format` as part of each `SlaveConfig`. Transports remain generic by accepting narrow behavior hooks; the Tauri shell wires each slave's rules into the TCP/RTU runtime and exposes typed commands to the React UI. The React UI adds a Rules workspace for common no-code rules, range mapping, and fault effects.

**Tech Stack:** Rust workspace crates (`simulation-engine`, `automation`, `transport-tcp`, `transport-serial`, `project-format`, `src-tauri`), React + TypeScript, Vitest, Cargo tests.

---

## Task 1: Core Rule Schema And Project Persistence

**Files:**
- Create: `crates/simulation-engine/src/rules.rs`
- Modify: `crates/simulation-engine/src/lib.rs`
- Modify: `crates/simulation-engine/src/model.rs`
- Modify: `crates/simulation-engine/src/runtime.rs`
- Modify: `crates/project-format/src/schema.rs`
- Test: `crates/simulation-engine/src/rules.rs`
- Test: `crates/project-format/src/package.rs`
- Fixture: `tests/fixtures/basic-project.mbsim` only if the existing fixture fails after schema extension

- [ ] **Step 1: Add rule domain model tests**

Add tests in `crates/simulation-engine/src/rules.rs` for:

```rust
#[test]
fn validates_mapping_range_lengths() {
    let rule = SimulationRule::mapping(
        "Mirror HR to IR",
        AreaRange::new(DataArea::HoldingRegisters, 10, 2),
        AreaRange::new(DataArea::InputRegisters, 20, 1),
        RuleAction::Copy,
    );

    assert_eq!(
        validate_rule(&rule).unwrap_err().to_string(),
        "source and target quantities must match for copy mapping"
    );
}

#[test]
fn default_slave_has_no_rules() {
    let config = SlaveConfig::tcp("TCP Slave", 1, 1502);
    assert!(config.rules.is_empty());
}
```

- [ ] **Step 2: Run failing Rust tests**

Run:

```powershell
cargo test -p simulation-engine rules
```

Expected: fail because `rules` module and `SlaveConfig.rules` do not exist.

- [ ] **Step 3: Implement serializable rule types**

Create `crates/simulation-engine/src/rules.rs` with focused types:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimulationRule {
    pub id: Uuid,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub kind: RuleKind,
    pub trigger: RuleTrigger,
    #[serde(default)]
    pub matcher: RequestMatcher,
    pub action: RuleAction,
}
```

Include `RuleKind::{Value, Mapping, Fault}`, `RuleTrigger::{OnSlaveStart, IntervalMs { interval_ms }, OnRead, OnWrite, OnRequest}`, `AreaRange`, `RequestMatcher`, `RuleAction`, `FaultEffect`, and `validate_rule`.

- [ ] **Step 4: Wire rule schema into slave configs**

Modify `SlaveConfig`:

```rust
#[serde(default)]
pub rules: Vec<SimulationRule>,
```

Constructors should initialize `rules: Vec::new()`. `SimulationRuntime::add_slave` and `replace_slaves` should preserve rules through cloned configs.

- [ ] **Step 5: Keep project schema backward compatible**

Keep `CURRENT_SCHEMA_VERSION` at `1` if older files can deserialize with default empty `rules`; only bump if tests prove incompatible. Add a package roundtrip assertion that rules survive save/open.

- [ ] **Step 6: Verify and commit**

Run:

```powershell
cargo test -p simulation-engine
cargo test -p project-format
```

Expected: all tests pass.

Commit:

```powershell
git add crates/simulation-engine crates/project-format tests/fixtures
git commit -m "feat: add simulation rule schema"
```

---

## Task 2: Value And Mapping Rule Evaluation

**Files:**
- Create: `crates/simulation-engine/src/rule_engine.rs`
- Modify: `crates/simulation-engine/src/lib.rs`
- Modify: `crates/automation/src/lib.rs`
- Modify: `crates/automation/src/rules.rs` or replace it with a focused expression evaluator module
- Test: `crates/simulation-engine/src/rule_engine.rs`
- Test: `crates/automation/src/lib.rs`

- [ ] **Step 1: Write evaluator tests**

Add tests for:

```rust
#[test]
fn copy_mapping_updates_input_register_from_holding_register() {
    let mut store = RegisterStore::new_full_range();
    store.set_register(DataArea::HoldingRegisters, 10, 123);
    let rule = SimulationRule::mapping(
        "mirror",
        AreaRange::new(DataArea::HoldingRegisters, 10, 1),
        AreaRange::new(DataArea::InputRegisters, 20, 1),
        RuleAction::Copy,
    );

    apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

    assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(123));
}

#[test]
fn formula_mapping_can_scale_source_value() {
    let mut store = RegisterStore::new_full_range();
    store.set_register(DataArea::HoldingRegisters, 10, 12);
    let rule = SimulationRule::mapping(
        "scale",
        AreaRange::new(DataArea::HoldingRegisters, 10, 1),
        AreaRange::new(DataArea::InputRegisters, 20, 1),
        RuleAction::Formula {
            expression: "clamp(source * 10 + 5, 0, 65535)".into(),
        },
    );

    apply_rule(&mut store, &rule, RuleContext::manual()).unwrap();

    assert_eq!(store.read_register(DataArea::InputRegisters, 20), Some(125));
}
```

- [ ] **Step 2: Run failing tests**

Run:

```powershell
cargo test -p simulation-engine rule_engine
cargo test -p automation
```

Expected: fail because the evaluator does not exist.

- [ ] **Step 3: Implement a small expression evaluator**

Implement allowed expression support only:

- numeric literals
- `source`, `target`, `index`, `timeMs`, `writeValue`
- `+`, `-`, `*`, `/`
- comparisons returning `0` or `1`
- `min`, `max`, `clamp`, `round`
- `random(min, max)` with deterministic seeded randomness in tests

Reject loops, imports, file/network access, and unknown identifiers by construction.

- [ ] **Step 4: Implement value and mapping actions**

Implement:

- `Fixed`
- `RandomInteger`
- `Increment`
- `Decrement`
- `Toggle`
- `Copy`
- `ScaleOffset`
- `Formula`

For bit areas, normalize nonzero values to `true`. For register areas, clamp to `0..=65535`.

- [ ] **Step 5: Verify and commit**

Run:

```powershell
cargo test -p automation
cargo test -p simulation-engine
```

Expected: all tests pass.

Commit:

```powershell
git add crates/automation crates/simulation-engine
git commit -m "feat: evaluate value simulation rules"
```

---

## Task 3: Runtime Commands And Periodic Scheduling

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/main.rs`
- Modify: `src-tauri/src/state.rs`
- Modify: `crates/simulation-engine/src/runtime.rs`
- Test: `src-tauri/src/commands.rs`
- Test: `crates/simulation-engine/src/runtime.rs`

- [ ] **Step 1: Add command-level tests**

Add tests for helper functions:

```rust
#[test]
fn adds_rule_to_selected_slave() {
    let mut runtime = SimulationRuntime::new();
    let id = runtime.add_slave(SlaveConfig::tcp("TCP", 1, 1502));
    let rule = sample_increment_rule();

    upsert_rule_in_runtime(&mut runtime, id, rule.clone()).unwrap();

    assert_eq!(runtime.slaves()[0].config.rules, vec![rule]);
}

#[test]
fn interval_rule_updates_store_when_tick_runs() {
    let mut runtime = SimulationRuntime::new();
    let id = runtime.add_slave(SlaveConfig::tcp("TCP", 1, 1502));
    upsert_rule_in_runtime(&mut runtime, id, sample_increment_rule()).unwrap();

    apply_interval_rules_for_slave(&runtime, id).unwrap();

    let value = runtime.slaves()[0]
        .store
        .lock()
        .unwrap()
        .read_register(DataArea::HoldingRegisters, 0);
    assert_eq!(value, Some(1));
}
```

- [ ] **Step 2: Run failing tests**

Run:

```powershell
cargo test -p modbus-slave-simulator-shell commands::tests::adds_rule
```

Expected: fail until helpers and commands exist.

- [ ] **Step 3: Expose Tauri commands**

Add:

- `list_rules(id: String) -> Result<Vec<SimulationRuleSummary>, String>`
- `upsert_rule(id: String, rule: SimulationRuleInput) -> Result<SimulationRuleSummary, String>`
- `delete_rule(id: String, rule_id: String) -> Result<(), String>`
- `set_rule_enabled(id: String, rule_id: String, enabled: bool) -> Result<SimulationRuleSummary, String>`
- `export_rules(id: String, path: String) -> Result<ProjectIoResult, String>`
- `import_rules(id: String, path: String) -> Result<Vec<SimulationRuleSummary>, String>`

Register them in `src-tauri/src/main.rs`.

- [ ] **Step 4: Add periodic scheduler**

When `start_slave` runs, spawn a lightweight scheduler for enabled interval rules. Store its stop flag/thread inside `RunningSlave` or add a sibling `RuleRunner` so `stop_slave` terminates it. Scheduler should:

- sleep at the smallest active interval, capped at sensible minimum such as `50 ms`
- lock only one store at a time
- call `apply_rule`
- log rule errors without stopping the slave

- [ ] **Step 5: Save rules with projects**

Ensure `project_from_runtime` snapshots `config.rules` together with latest register values. `open_project` should load rules and keep slaves stopped.

- [ ] **Step 6: Verify and commit**

Run:

```powershell
cargo test -p modbus-slave-simulator-shell
cargo test -p simulation-engine
```

Expected: all tests pass.

Commit:

```powershell
git add src-tauri crates/simulation-engine
git commit -m "feat: manage simulation rules at runtime"
```

---

## Task 4: Fault Simulation And Transport Hooks

**Files:**
- Modify: `crates/simulation-engine/src/rule_engine.rs`
- Modify: `crates/transport-tcp/src/server.rs`
- Modify: `crates/transport-serial/src/server.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `crates/simulation-engine/src/rule_engine.rs`
- Test: `crates/transport-tcp/src/server.rs`
- Test: `crates/transport-serial/src/server.rs`

- [ ] **Step 1: Add fault matcher tests**

Add tests:

```rust
#[test]
fn forced_exception_matches_function_and_address() {
    let rule = forced_exception_rule(0x03, 10, 2, 2);
    let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x0A, 0x00, 0x01]).unwrap();

    assert_eq!(
        decide_fault(&[rule], &request),
        Some(FaultDecision::ForceException { code: 2 })
    );
}

#[test]
fn non_matching_fault_rule_does_not_apply() {
    let rule = forced_exception_rule(0x04, 10, 2, 2);
    let request = RuleRequestContext::from_pdu(1, &[0x03, 0x00, 0x0A, 0x00, 0x01]).unwrap();

    assert_eq!(decide_fault(&[rule], &request), None);
}
```

- [ ] **Step 2: Run failing tests**

Run:

```powershell
cargo test -p simulation-engine fault
cargo test -p transport-tcp fault
```

Expected: fail until fault model integration exists.

- [ ] **Step 3: Add transport behavior hook types**

TCP hook should receive unit ID, function code, request bytes, parsed PDU, and a mutable store reference before response write. It can return:

- continue normally
- delay response
- skip response
- force exception PDU
- disconnect

RTU hook should support the same except TCP disconnect; RTU CRC corruption is applied after building response bytes.

- [ ] **Step 4: Wire rules into hooks from Tauri**

At `start_slave`, clone the slave's enabled rules into the hook. The hook should:

- apply on-read mapping rules before `0x01`, `0x02`, `0x03`, and `0x04` responses, and apply on-write mapping rules after successful `0x05`, `0x06`, `0x0F`, `0x10`, `0x16`, and `0x17` writes
- decide fault effect
- return a transport decision

Keep hook code in small helper functions in `src-tauri/src/commands.rs`; do not put rule matching inside transport crates.

- [ ] **Step 5: Log fault-triggered traffic**

When a fault rule forces exception, delays, drops, corrupts CRC, or disconnects, traffic event status should include useful information. Minimum acceptable behavior:

- forced exception logs Modbus exception code
- no response/drop logs `Transport`
- delayed response keeps normal status but elapsed time includes delay

- [ ] **Step 6: Verify and commit**

Run:

```powershell
cargo test -p simulation-engine
cargo test -p transport-tcp
cargo test -p transport-serial
cargo test -p modbus-slave-simulator-shell
```

Expected: all tests pass.

Commit:

```powershell
git add crates/transport-tcp crates/transport-serial crates/simulation-engine src-tauri
git commit -m "feat: add fault simulation hooks"
```

---

## Task 5: Rules UI And Client API

**Files:**
- Modify: `src/api/types.ts`
- Modify: `src/api/client.ts`
- Modify: `src/i18n.ts`
- Modify: `src/components/workbench/Workbench.tsx`
- Create: `src/components/rules/RulesPanel.tsx`
- Create: `src/components/rules/RuleEditor.tsx`
- Create: `src/components/rules/ruleDefaults.ts`
- Modify: `src/styles.css`
- Test: `src/api/client.test.ts`
- Test: `src/components/workbench/Workbench.test.tsx`

- [ ] **Step 1: Add TypeScript API tests**

Add client tests that mock `invoke` and assert:

- `listRules(slaveId)` invokes `list_rules`
- `upsertRule(slaveId, rule)` invokes `upsert_rule`
- `deleteRule(slaveId, ruleId)` invokes `delete_rule`
- `setRuleEnabled(slaveId, ruleId, enabled)` invokes `set_rule_enabled`

- [ ] **Step 2: Run failing frontend tests**

Run:

```powershell
pnpm test -- src/api/client.test.ts
```

Expected: fail until client functions exist.

- [ ] **Step 3: Add shared frontend rule types**

Define `SimulationRule`, `RuleKind`, `RuleTrigger`, `AreaRange`, `RuleAction`, `FaultEffect`, and `RuleSummary` in `src/api/types.ts` with property names matching Rust `camelCase` serde.

- [ ] **Step 4: Build rules panel**

`RulesPanel` should show:

- rule list
- enable checkbox
- type badge
- trigger
- target summary
- edit/delete buttons
- "New rule" button

`RuleEditor` should support first release fields:

- name
- enabled
- type: value, mapping, fault
- trigger: every N ms, when read, when written, on request
- source and target area/range for mapping
- action: fixed, random, increment, decrement, toggle, copy, scale/offset, formula
- fault effect: delay, no response, forced exception, TCP disconnect, RTU bad CRC

- [ ] **Step 5: Integrate into workbench layout**

Add a compact view switch for "Registers" and "Rules" inside the main pane. Keep the existing first screen on registers. Do not nest cards inside cards; use existing panel styling.

- [ ] **Step 6: Add bilingual strings**

Add English and Chinese labels for Rules UI. Keep text short and operational.

- [ ] **Step 7: Verify and commit**

Run:

```powershell
pnpm test
pnpm build
```

Expected: all tests and build pass.

Commit:

```powershell
git add src
git commit -m "feat: add rules workspace UI"
```

---

## Task 6: Import Export, Docs, And End-To-End Verification

**Files:**
- Modify: `README.md`
- Modify: `docs/development.md`
- Modify: `tests/smoke/long-running-tcp.md`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src/components/rules/RulesPanel.tsx`
- Optional Create: `tests/fixtures/rules-project.mbsim`

- [ ] **Step 1: Add JSON import/export smoke tests**

Add Rust helper tests ensuring exported rules JSON can be imported into another slave and invalid files report validation errors.

- [ ] **Step 2: Update docs**

README should mention:

- configurable data rules
- range mapping between data areas
- fault simulation
- preview stability warning remains
- no device-specific behavior is bundled as a fixed product assumption

- [ ] **Step 3: Manual desktop verification**

Run:

```powershell
pnpm dev:desktop
```

Verify:

- create TCP slave
- create interval increment rule for holding register 0
- start slave and observe value changes
- create mapping rule `IR[20] = HR[0] * 10`
- write HR 0 and observe IR 20
- create forced exception for function `0x03` address `0`
- use a Modbus client request and observe exception plus traffic log row
- save project, reopen it, and confirm rules remain

- [ ] **Step 4: Full verification**

Run:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

Expected: all pass.

- [ ] **Step 5: Commit**

```powershell
git add README.md docs tests src-tauri src
git commit -m "docs: document rule and fault simulation"
```

---

## Self Review

- Spec coverage: Task 1 covers stored rule model; Task 2 covers data changes and HR/IR mapping; Task 3 covers runtime commands and periodic behavior; Task 4 covers fault simulation; Task 5 covers UI; Task 6 covers import/export, docs, and end-to-end checks.
- Scope control: JavaScript scripting and device-specific templates remain out of this implementation, matching the design.
- Risk: Transport hook changes are the highest-risk area because they touch TCP and RTU behavior. Task 4 keeps hook interfaces narrow and requires transport-specific tests before UI polish.
- Type consistency: Rust and TypeScript use camelCase serde/invoke names. Data area keys must stay aligned with existing `DataAreaKey` values: `coils`, `discreteInputs`, `inputRegisters`, `holdingRegisters`.
