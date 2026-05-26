export interface CreateTcpSlaveInput {
  name: string;
  unitId: number;
  port: number;
}

export interface CreateRtuSlaveInput {
  name: string;
  unitId: number;
  portName: string;
  baudRate: number;
  parity: string;
  dataBits: number;
  stopBits: number;
}

export interface TestRtuPortInput {
  portName: string;
  baudRate: number;
}

export interface SerialPortInfo {
  portName: string;
  portType: string;
}

export interface SlaveSummary {
  id: string;
  name: string;
  unitId: number;
  transport: "tcp" | "rtu";
  endpoint: string;
  status: "Stopped" | "Running";
}

export interface SlaveControlResult {
  id: string;
  status: "Stopped" | "Running";
  message: string;
}

export interface RegisterValue {
  address: number;
  value: number;
}

export type DataAreaKey =
  | "coils"
  | "discreteInputs"
  | "inputRegisters"
  | "holdingRegisters";

export interface DataValue {
  address: number;
  value: number;
}

export interface TrafficEventInfo {
  id: string;
  at: string;
  slaveId: string;
  slaveName: string;
  unitId: number;
  functionCode: string;
  requestHex: string;
  responseHex: string;
  status: string;
  elapsedMs: number;
}

export interface TrafficLogInfo {
  enabled: boolean;
  path: string;
}

export interface ProjectIoResult {
  path: string;
  name: string;
  slaveCount: number;
}

export type SlaveId = string;

export type SlaveCount = number;
