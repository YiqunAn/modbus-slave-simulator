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

export interface AreaRange {
  area: DataAreaKey;
  start: number;
  quantity: number;
}

export type RuleKind =
  | {
      type: "value";
      target: AreaRange;
    }
  | {
      type: "mapping";
      source: AreaRange;
      target: AreaRange;
    }
  | {
      type: "fault";
    };

export type RuleTrigger =
  | {
      type: "onSlaveStart";
    }
  | {
      type: "intervalMs";
      intervalMs: number;
    }
  | {
      type: "onRead";
    }
  | {
      type: "onWrite";
    }
  | {
      type: "onRequest";
    };

export interface RequestMatcher {
  unitId?: number | null;
  functionCode?: number | null;
  area?: DataAreaKey | null;
  start?: number | null;
  quantity?: number | null;
}

export type FaultEffect =
  | {
      type: "delay";
      delayMs: number;
    }
  | {
      type: "noResponse";
    }
  | {
      type: "forceException";
      exceptionCode: number;
    }
  | {
      type: "disconnect";
    }
  | {
      type: "corruptCrc";
    };

export type RuleAction =
  | {
      type: "fixed";
      value: number;
    }
  | {
      type: "randomInteger";
      min: number;
      max: number;
    }
  | {
      type: "increment";
      step: number;
    }
  | {
      type: "decrement";
      step: number;
    }
  | {
      type: "toggle";
    }
  | {
      type: "copy";
    }
  | {
      type: "scaleOffset";
      scale: number;
      offset: number;
    }
  | {
      type: "formula";
      expression: string;
    }
  | {
      type: "fault";
      effect: FaultEffect;
    };

export interface SimulationRule {
  id: string;
  name: string;
  enabled: boolean;
  kind: RuleKind;
  trigger: RuleTrigger;
  matcher: RequestMatcher;
  action: RuleAction;
}

export interface RuleSummary {
  id: string;
  name: string;
  enabled: boolean;
  kind: RuleKind["type"];
  trigger: string;
  target: string | null;
  source: string | null;
  rule?: SimulationRule;
}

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
