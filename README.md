# Modbus Slave Simulator

An Apache-2.0, cross-platform desktop Modbus slave simulator built with Tauri,
React, and Rust.

Status: open-source preview. The project is useful for local testing and early
feedback, but it has not gone through full protocol conformance, hardware,
long-running, or cross-platform validation. It is not presented as
production-stable software yet, and feedback, bug reports, compatibility notes,
and feature suggestions are very welcome.

## Latest Release

**v0.2.0** adds configurable data rules, range mapping, lightweight formulas,
fault simulation, project save/open, rule import/export, detailed RX/TX traffic
logging, automatic local traffic logs, bilingual UI copy, and a lighter startup
presentation. See [CHANGELOG.md](CHANGELOG.md) for details.

This release is still a preview. Please validate it against your own Modbus
masters, serial drivers, virtual ports, and devices before using it in important
workflows.

## English

### What It Is

Modbus Slave Simulator is a desktop workbench for creating and running local
Modbus slave devices while developing or testing Modbus masters.

The app is designed around common Modbus slave simulation workflows: configure
a simulated slave, run it over TCP or RTU, inspect traffic, edit data areas, and
save the project so the setup can be reopened later.

### Current Capabilities

- Create Modbus TCP and Modbus RTU slave endpoints from the desktop UI.
- Start and stop each configured slave.
- RTU serial settings: port name, baud rate, parity, data bits, stop bits, and
  unit ID filtering.
- TCP slave binding on the configured local address and port, with unit ID
  filtering.
- Browse and edit all four standard Modbus data areas.
- Define configurable data rules for fixed values, random values, increments,
  toggles, range copy, scale/offset, and formulas.
- Link ranges across data areas, such as mirroring holding registers into input
  registers.
- Simulate response delays, no-response timeouts, forced Modbus exceptions, TCP
  disconnects, and RTU bad CRC responses.
- Import and export rule sets as JSON files.
- Capture recent RTU and TCP traffic with function code, status, request,
  response, and elapsed time.
- Auto-save traffic events to local daily JSONL log files for high-frequency
  polling sessions.
- Save and open `.mbsim` project files, including sparse non-default values
  from all four data areas.
- English and Chinese UI labels, plus this bilingual README.
- Modular Rust crates for protocol core, runtime, project format, TCP transport,
  serial transport, formula evaluation, and the Tauri shell.

### Supported Transports

- **Modbus TCP slave**: listens on the configured bind address and TCP port.
- **Modbus RTU serial slave**: opens the configured serial port and responds to
  matching unit IDs.

### Supported Function Codes

| Code | Name |
| --- | --- |
| `0x01` | Read Coils |
| `0x02` | Read Discrete Inputs |
| `0x03` | Read Holding Registers |
| `0x04` | Read Input Registers |
| `0x05` | Write Single Coil |
| `0x06` | Write Single Register |
| `0x08` | Diagnostics |
| `0x0B` | Get Comm Event Counter |
| `0x0F` | Write Multiple Coils |
| `0x10` | Write Multiple Registers |
| `0x11` | Report Server ID |
| `0x16` | Mask Write Register |
| `0x17` | Read/Write Multiple Registers |

Unsupported function codes return Modbus exception responses.

### Data Areas

The simulator models the four standard Modbus data areas:

- Coils
- Discrete Inputs
- Input Registers
- Holding Registers

Protocol writes follow Modbus semantics: coils and holding registers are
writable by Modbus requests, while discrete inputs and input registers are
read-only to masters. The UI can preset all four areas for simulation.

### Rules And Fault Simulation

Rules are generic simulation behavior; the app does not bundle a fixed
device-specific workflow. A rule can run on slave start, on an interval, when a
matching request is read or written, or on every request.

Supported data actions include fixed values, random integers, increment,
decrement, toggle, copy, scale/offset, and lightweight formulas. Formulas are
not JavaScript; they use a small allowlisted expression model with variables
such as `source`, `target`, `index`, `timeMs`, and `writeValue`.

Fault rules can delay a response, skip a response, force a Modbus exception,
disconnect TCP, or corrupt an RTU CRC. Matchers can target unit ID, function
code, data area, and address range.

### Project Files

Projects are saved as `.mbsim` files. The current package format is a zip
container with:

- `project.json`
- `rules/`
- `scripts/`

The current schema version is `1`. Opening a project replaces the current
runtime slave list and stops running slaves before loading.

Rules are saved with each slave in the project. Rule sets can also be exported
and imported as standalone JSON files from the Rules workspace.

### Development

Install dependencies:

```powershell
pnpm install
```

Run the web UI:

```powershell
pnpm dev
```

Run the desktop app in development mode:

```powershell
pnpm tauri dev
```

The helper script starts Vite on a free port and launches Tauri with the
matching dev URL:

```powershell
pnpm dev:desktop
```

Run checks:

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

Build/package the desktop app:

```powershell
pnpm tauri build
```

Build only the Windows NSIS installer:

```powershell
pnpm tauri build --bundles nsis
```

### Repository Layout

- `crates/modbus-core`: Modbus frames, CRC, data areas, register store, and
  function handling.
- `crates/simulation-engine`: slave configuration, runtime state, initial
  values, rule definitions, rule evaluation, and simulation events.
- `crates/project-format`: `.mbsim` project schema and package read/write
  support.
- `crates/transport-tcp`: Modbus TCP slave transport.
- `crates/transport-serial`: Modbus RTU serial transport.
- `crates/automation`: lightweight formula evaluation and future automation
  primitives.
- `src`: React workbench UI.
- `src-tauri`: Tauri desktop shell and commands.

### Known Limitations

- The project has not been fully tested against all Modbus devices, function
  combinations, serial drivers, operating systems, or long-running polling
  workloads.
- Please do not rely on this preview release for safety-critical or production
  control systems without your own validation.
- TCP framing is still simple and assumes each socket read contains one complete
  MBAP frame.
- The UI focuses on the core workbench and does not yet expose every advanced
  formatting, scripting, or automation workflow.
- Rule formulas are intentionally limited and sandboxed; full user scripting is
  not part of this preview.
- Serial behavior depends on the host operating system, drivers, permissions,
  and available hardware.
- Long-running validation across Windows, macOS, and Linux is still in
  progress.

### Feedback

Please open GitHub issues for bugs, device compatibility results, protocol edge
cases, UI problems, and feature requests. Real-world master/slave traces are
especially helpful when reporting communication problems.

### Roadmap

- Improve TCP stream framing for fragmented and coalesced MBAP frames.
- Add richer project validation and compatibility diagnostics.
- Expand register display formats and bulk editing.
- Add optional advanced scripting once the UI-configured rule workflow is
  stable.
- Add release automation, CI, and contributor documentation before a stable
  release.

## 中文

状态：开源预览版。这个项目适合本地测试和早期反馈，但还没有经过完整的协议一致性、
硬件、长时间运行和跨平台验证。目前不把它标称为生产稳定版。非常欢迎通过 GitHub
Issues 提交 bug、设备兼容性反馈、协议边界情况和功能建议。

## 最新版本

**v0.2.0** 新增可配置数据规则、范围映射、轻量公式、故障模拟、项目保存/打开、
规则导入/导出、RX/TX 通讯日志、本地自动日志保存、中英双语界面文案，以及更轻的
启动展示。详细内容见 [CHANGELOG.md](CHANGELOG.md)。

这个版本仍然是预览版。请先结合自己的 Modbus 主站、串口驱动、虚拟串口和实际设备
进行验证，再用于重要工作流。

### 项目定位

Modbus Slave Simulator 是一个基于 Tauri、React 和 Rust 的跨平台桌面
Modbus 从站模拟器。它面向需要本地、可检查从站端点的工程师和开发者，
用于开发、调试或测试 Modbus 主站软件。

这个项目面向常见的 Modbus 从站仿真工作流：配置模拟从站，通过 TCP 或 RTU
运行，查看通讯，编辑数据区，并把项目保存下来供下次继续使用。

### 当前能力

- 在桌面界面中创建 Modbus TCP 和 Modbus RTU 从站端点。
- 启动和停止每个已配置的从站。
- RTU 串口参数：端口名、波特率、校验位、数据位、停止位，以及 Unit ID
  过滤。
- TCP 从站按配置的本地地址和端口监听，并按 Unit ID 过滤。
- 查看和编辑四个标准 Modbus 数据区。
- 配置通用数据规则，例如固定值、随机值、递增、翻转、范围复制、倍率/偏移和公式。
- 在不同数据区之间做范围映射，例如把保持寄存器镜像到输入寄存器。
- 模拟响应延迟、无响应超时、强制 Modbus 异常、TCP 断开和 RTU 坏 CRC 响应。
- 将规则集作为 JSON 文件导入和导出。
- 捕获近期 RTU 和 TCP 通讯，包含功能码、状态、请求、响应和耗时。
- 将通讯事件自动追加保存到本地按天分割的 JSONL 日志文件，便于高频轮询时追溯完整记录。
- 保存和打开 `.mbsim` 项目文件，并保存四个数据区中的非默认值。
- 程序界面支持英文和中文，本 README 也提供中英双语说明。
- Rust 代码按协议核心、运行时、项目格式、TCP 传输、串口传输、公式求值
  和 Tauri 外壳拆分，方便后续开源维护。

### 支持的传输方式

- **Modbus TCP 从站**：监听配置的绑定地址和 TCP 端口。
- **Modbus RTU 串口从站**：打开配置的串口，并响应匹配 Unit ID 的请求。

### 支持的功能码

| 功能码 | 名称 |
| --- | --- |
| `0x01` | 读线圈 |
| `0x02` | 读离散输入 |
| `0x03` | 读保持寄存器 |
| `0x04` | 读输入寄存器 |
| `0x05` | 写单个线圈 |
| `0x06` | 写单个寄存器 |
| `0x08` | 诊断 |
| `0x0B` | 获取通讯事件计数器 |
| `0x0F` | 写多个线圈 |
| `0x10` | 写多个寄存器 |
| `0x11` | 报告服务端 ID |
| `0x16` | 掩码写寄存器 |
| `0x17` | 读/写多个寄存器 |

未支持的功能码会返回 Modbus 异常响应。

### 数据区

模拟器包含四个标准 Modbus 数据区：

- Coils / 线圈
- Discrete Inputs / 离散输入
- Input Registers / 输入寄存器
- Holding Registers / 保持寄存器

协议写入遵循 Modbus 语义：主站请求可以写线圈和保持寄存器；离散输入和输入
寄存器对主站是只读的。界面中可以为四个数据区预设值，方便模拟设备状态。

### 规则和故障模拟

规则是通用仿真行为，项目不会内置某个具体设备的固定流程。规则可以在从站启动时、
按时间间隔、匹配读请求、匹配写请求或每个请求到达时触发。

数据规则支持固定值、随机整数、递增、递减、翻转、复制、倍率/偏移和轻量公式。
公式不是 JavaScript，而是一个受限表达式模型，可使用 `source`、`target`、
`index`、`timeMs`、`writeValue` 等变量。

故障规则可以模拟响应延迟、跳过响应、强制 Modbus 异常、TCP 断开和 RTU CRC
错误。匹配条件可以限定 Unit ID、功能码、数据区和地址范围。

### 项目文件

项目保存为 `.mbsim` 文件。当前 `.mbsim` 是 zip 容器，包含：

- `project.json`
- `rules/`
- `scripts/`

当前 schema 版本为 `1`。打开项目时，应用会先停止当前正在运行的从站，然后
用项目中的从站列表替换当前运行时配置。

规则会随每个从站保存到项目文件中，也可以在规则工作区单独导入/导出 JSON
规则集。

### 开发、构建和打包

安装依赖：

```powershell
pnpm install
```

运行 Web UI：

```powershell
pnpm dev
```

以开发模式运行桌面应用：

```powershell
pnpm tauri dev
```

辅助脚本会自动寻找空闲 Vite 端口，并用匹配的 dev URL 启动 Tauri：

```powershell
pnpm dev:desktop
```

运行检查：

```powershell
cargo test --workspace
pnpm test
pnpm build
cargo check --workspace
```

构建/打包桌面应用：

```powershell
pnpm tauri build
```

只构建 Windows NSIS 安装包：

```powershell
pnpm tauri build --bundles nsis
```

### 仓库结构

- `crates/modbus-core`：Modbus 帧、CRC、数据区、寄存器存储和功能码处理。
- `crates/simulation-engine`：从站配置、运行时状态、初始值、规则定义、规则执行和仿真事件。
- `crates/project-format`：`.mbsim` 项目 schema 和包读写。
- `crates/transport-tcp`：Modbus TCP 从站传输。
- `crates/transport-serial`：Modbus RTU 串口传输。
- `crates/automation`：轻量公式求值和后续自动化能力基础。
- `src`：React 工作台界面。
- `src-tauri`：Tauri 桌面外壳和命令。

### 已知限制

- TCP 分帧仍较简单，目前假设每次 socket 读取都得到一个完整 MBAP 帧。
- UI 当前聚焦核心工作台流程，尚未暴露所有高级格式化、脚本或自动化工作流。
- 规则公式是受限且隔离的轻量表达式；完整用户脚本不属于当前预览版范围。
- 串口行为依赖宿主系统、驱动、权限和可用硬件。
- Windows、macOS、Linux 上的长时间运行验证仍在推进中。

### 路线图

- 改进 TCP 流式分帧，支持拆包和粘包场景。
- 增强项目校验和兼容性诊断能力。
- 扩展寄存器显示格式和批量编辑能力。
- 在 UI 配置规则流程稳定后，再加入可选高级脚本能力。
- 在稳定版前补齐发布自动化、CI 和贡献者文档。
