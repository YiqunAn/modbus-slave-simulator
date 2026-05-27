# Changelog

## v0.2.0 - Rules, Faults, Persistence, and Release Packaging

This is still an open-source preview release. It has not gone through full
protocol conformance, hardware, long-running, or cross-platform validation.
Please validate it against your own devices and workflows before relying on it.

### Highlights

- Added a Rules workspace for configurable value, mapping, formula, and
  interval behaviors.
- Added fault simulation for delays, no responses, forced exceptions, TCP
  disconnects, and RTU CRC corruption.
- Added rule import/export as JSON and project save/open through `.mbsim`
  packages.
- Added detailed traffic RX/TX display and automatic local JSONL traffic logs.
- Improved RTU/TCP request handling, function-code coverage, and live rule
  updates while a slave is running.
- Improved startup presentation with a lightweight startup shell instead of a
  blank white window.
- Clarified trigger labels as Any request, Read request, and Write request.
- Added bilingual English/Chinese UI and documentation updates.

### Known Notes

- TCP stream framing is still simple and needs more work for fragmented or
  coalesced MBAP frames.
- Full user scripting is intentionally not enabled yet; formulas use a limited
  expression evaluator.
- Serial behavior depends on local drivers, virtual serial tools, permissions,
  and operating system behavior.
- Please report compatibility results and edge cases through GitHub issues.

## v0.2.0 - 规则、故障模拟、项目保存和安装包发布

这仍然是开源预览版，还没有经过完整的协议一致性、硬件、长时间运行和跨平台验证。
请在自己的设备和工作流中验证后再用于重要场景。

### 更新重点

- 新增规则工作区，可配置固定值、映射、公式、定时变化等行为。
- 新增故障模拟：延迟响应、无响应、强制异常、TCP 断开、RTU CRC 错误。
- 新增规则 JSON 导入/导出，以及 `.mbsim` 项目保存/打开。
- 通讯日志显示 RX/TX 帧，并自动保存本地 JSONL 日志。
- 改进 RTU/TCP 请求处理、功能码覆盖和运行中规则更新。
- 改进启动体验，用轻量启动壳替代纯白窗口。
- 将触发条件文案明确为任意请求、读请求、写请求。
- 补充中英双语 UI 和文档说明。

### 已知说明

- TCP 流式分帧仍较简单，后续需要加强拆包/粘包处理。
- 暂未开放完整用户脚本；公式使用受限表达式求值器。
- 串口行为会受本机驱动、虚拟串口工具、权限和操作系统影响。
- 欢迎通过 GitHub issues 反馈兼容性结果和协议边界问题。
