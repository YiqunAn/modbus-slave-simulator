import { invoke } from "@tauri-apps/api/core";
import type {
  CreateRtuSlaveInput,
  CreateTcpSlaveInput,
  DataAreaKey,
  DataValue,
  ProjectIoResult,
  RegisterValue,
  RuleSummary,
  SerialPortInfo,
  SimulationRule,
  SlaveControlResult,
  SlaveCount,
  SlaveId,
  SlaveSummary,
  TestRtuPortInput,
  TrafficEventInfo,
  TrafficLogInfo,
} from "./types";

export function createTcpSlave(input: CreateTcpSlaveInput): Promise<SlaveId> {
  return invoke<SlaveId>("create_tcp_slave", {
    name: input.name,
    unitId: input.unitId,
    port: input.port,
  });
}

export function createRtuSlave(input: CreateRtuSlaveInput): Promise<SlaveId> {
  return invoke<SlaveId>("create_rtu_slave", {
    name: input.name,
    unitId: input.unitId,
    portName: input.portName,
    baudRate: input.baudRate,
    parity: input.parity,
    dataBits: input.dataBits,
    stopBits: input.stopBits,
  });
}

export function getSlaveCount(): Promise<SlaveCount> {
  return invoke<SlaveCount>("get_slave_count");
}

export function listSlaves(): Promise<SlaveSummary[]> {
  return invoke<SlaveSummary[]>("list_slaves");
}

export function listSerialPorts(): Promise<SerialPortInfo[]> {
  return invoke<SerialPortInfo[]>("list_serial_ports");
}

export function testRtuPort(input: TestRtuPortInput): Promise<string> {
  return invoke<string>("test_rtu_port", {
    portName: input.portName,
    baudRate: input.baudRate,
  });
}

export function startSlave(id: SlaveId): Promise<SlaveControlResult> {
  return invoke<SlaveControlResult>("start_slave", { id });
}

export function stopSlave(id: SlaveId): Promise<SlaveControlResult> {
  return invoke<SlaveControlResult>("stop_slave", { id });
}

export function readHoldingRegisters(
  id: SlaveId,
  start: number,
  quantity: number,
): Promise<RegisterValue[]> {
  return invoke<RegisterValue[]>("read_holding_registers", {
    id,
    start,
    quantity,
  });
}

export function readDataArea(
  id: SlaveId,
  area: DataAreaKey,
  start: number,
  quantity: number,
): Promise<DataValue[]> {
  return invoke<DataValue[]>("read_data_area", {
    id,
    area,
    start,
    quantity,
  });
}

export function writeDataValue(
  id: SlaveId,
  area: DataAreaKey,
  address: number,
  value: number,
): Promise<DataValue> {
  return invoke<DataValue>("write_data_value", {
    id,
    area,
    address,
    value,
  });
}

export function listRules(id: SlaveId): Promise<RuleSummary[]> {
  return invoke<RuleSummary[]>("list_rules", { id });
}

export function upsertRule(
  id: SlaveId,
  rule: SimulationRule,
): Promise<RuleSummary> {
  return invoke<RuleSummary>("upsert_rule", { id, rule });
}

export function deleteRule(id: SlaveId, ruleId: string): Promise<void> {
  return invoke<void>("delete_rule", { id, ruleId });
}

export function setRuleEnabled(
  id: SlaveId,
  ruleId: string,
  enabled: boolean,
): Promise<RuleSummary> {
  return invoke<RuleSummary>("set_rule_enabled", { id, ruleId, enabled });
}

export function exportRules(
  id: SlaveId,
  path: string,
): Promise<ProjectIoResult> {
  return invoke<ProjectIoResult>("export_rules", { id, path });
}

export function importRules(
  id: SlaveId,
  path: string,
): Promise<RuleSummary[]> {
  return invoke<RuleSummary[]>("import_rules", { id, path });
}

export function listTrafficEvents(id?: SlaveId): Promise<TrafficEventInfo[]> {
  return invoke<TrafficEventInfo[]>("list_traffic_events", { id });
}

export function getTrafficLogInfo(): Promise<TrafficLogInfo> {
  return invoke<TrafficLogInfo>("get_traffic_log_info");
}

export function saveProject(
  path: string,
  name: string,
): Promise<ProjectIoResult> {
  return invoke<ProjectIoResult>("save_project", { path, name });
}

export function openProject(path: string): Promise<ProjectIoResult> {
  return invoke<ProjectIoResult>("open_project", { path });
}
