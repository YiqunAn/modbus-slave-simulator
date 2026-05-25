import { invoke } from "@tauri-apps/api/core";
import type { CreateTcpSlaveInput, SlaveCount, SlaveId } from "./types";

export function createTcpSlave(input: CreateTcpSlaveInput): Promise<SlaveId> {
  return invoke<SlaveId>("create_tcp_slave", {
    name: input.name,
    unitId: input.unitId,
    port: input.port,
  });
}

export function getSlaveCount(): Promise<SlaveCount> {
  return invoke<SlaveCount>("get_slave_count");
}
