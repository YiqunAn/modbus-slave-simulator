import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  createRtuSlave,
  createTcpSlave,
  getTrafficLogInfo,
  getSlaveCount,
  listTrafficEvents,
  listSerialPorts,
  listSlaves,
  openProject,
  readDataArea,
  readHoldingRegisters,
  saveProject,
  startSlave,
  stopSlave,
  testRtuPort,
  writeDataValue,
} from "./client";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe("api client", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("passes TCP slave fields to the Tauri command", async () => {
    invokeMock.mockResolvedValue("slave-1");

    await expect(
      createTcpSlave({ name: "Slave 1", unitId: 1, port: 1502 }),
    ).resolves.toBe("slave-1");

    expect(invokeMock).toHaveBeenCalledWith("create_tcp_slave", {
      name: "Slave 1",
      unitId: 1,
      port: 1502,
    });
  });

  it("reads the current slave count", async () => {
    invokeMock.mockResolvedValue(2);

    await expect(getSlaveCount()).resolves.toBe(2);

    expect(invokeMock).toHaveBeenCalledWith("get_slave_count");
  });

  it("passes RTU slave fields to the Tauri command", async () => {
    invokeMock.mockResolvedValue("slave-rtu");

    await expect(
      createRtuSlave({
        name: "RTU Slave",
        unitId: 1,
        portName: "COM3",
        baudRate: 9600,
        parity: "None",
        dataBits: 8,
        stopBits: 1,
      }),
    ).resolves.toBe("slave-rtu");

    expect(invokeMock).toHaveBeenCalledWith("create_rtu_slave", {
      name: "RTU Slave",
      unitId: 1,
      portName: "COM3",
      baudRate: 9600,
      parity: "None",
      dataBits: 8,
      stopBits: 1,
    });
  });

  it("lists configured slaves and serial ports", async () => {
    invokeMock
      .mockResolvedValueOnce([
        {
          id: "slave-1",
          name: "TCP Slave",
          unitId: 1,
          transport: "tcp",
          endpoint: "127.0.0.1:1502",
        },
      ])
      .mockResolvedValueOnce([{ portName: "COM3", portType: "USB" }]);

    await expect(listSlaves()).resolves.toHaveLength(1);
    await expect(listSerialPorts()).resolves.toEqual([
      { portName: "COM3", portType: "USB" },
    ]);

    expect(invokeMock).toHaveBeenNthCalledWith(1, "list_slaves");
    expect(invokeMock).toHaveBeenNthCalledWith(2, "list_serial_ports");
  });

  it("requests an RTU port open test", async () => {
    invokeMock.mockResolvedValue("Opened COM3 at 9600 baud");

    await expect(
      testRtuPort({ portName: "COM3", baudRate: 9600 }),
    ).resolves.toContain("COM3");

    expect(invokeMock).toHaveBeenCalledWith("test_rtu_port", {
      portName: "COM3",
      baudRate: 9600,
    });
  });

  it("starts and stops a configured slave through Tauri", async () => {
    invokeMock
      .mockResolvedValueOnce({
        id: "slave-rtu",
        status: "Running",
        message: "RTU Slave running.",
      })
      .mockResolvedValueOnce({
        id: "slave-rtu",
        status: "Stopped",
        message: "RTU Slave stopped.",
      });

    await expect(startSlave("slave-rtu")).resolves.toMatchObject({
      status: "Running",
    });
    await expect(stopSlave("slave-rtu")).resolves.toMatchObject({
      status: "Stopped",
    });

    expect(invokeMock).toHaveBeenNthCalledWith(1, "start_slave", {
      id: "slave-rtu",
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "stop_slave", {
      id: "slave-rtu",
    });
  });

  it("reads holding register rows for the selected slave", async () => {
    invokeMock.mockResolvedValue([{ address: 0, value: 3 }]);

    await expect(readHoldingRegisters("slave-rtu", 0, 64)).resolves.toEqual([
      { address: 0, value: 3 },
    ]);

    expect(invokeMock).toHaveBeenCalledWith("read_holding_registers", {
      id: "slave-rtu",
      start: 0,
      quantity: 64,
    });
  });

  it("reads and writes any Modbus data area for the selected slave", async () => {
    invokeMock
      .mockResolvedValueOnce([{ address: 0, value: 1 }])
      .mockResolvedValueOnce({ address: 0, value: 0 });

    await expect(readDataArea("slave-rtu", "coils", 0, 64)).resolves.toEqual([
      { address: 0, value: 1 },
    ]);
    await expect(
      writeDataValue("slave-rtu", "coils", 0, 0),
    ).resolves.toEqual({ address: 0, value: 0 });

    expect(invokeMock).toHaveBeenNthCalledWith(1, "read_data_area", {
      id: "slave-rtu",
      area: "coils",
      start: 0,
      quantity: 64,
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "write_data_value", {
      id: "slave-rtu",
      area: "coils",
      address: 0,
      value: 0,
    });
  });

  it("lists protocol traffic events for the selected slave", async () => {
    invokeMock.mockResolvedValue([
      {
        id: "event-1",
        at: "10:45:00",
        slaveId: "slave-rtu",
        slaveName: "RTU Slave",
        unitId: 1,
        functionCode: "0x10 Write Multiple Registers",
        requestHex: "01 10",
        responseHex: "01 10",
        status: "OK",
        elapsedMs: 1,
      },
    ]);

    await expect(listTrafficEvents("slave-rtu")).resolves.toHaveLength(1);

    expect(invokeMock).toHaveBeenCalledWith("list_traffic_events", {
      id: "slave-rtu",
    });
  });

  it("reads local traffic log auto-save info", async () => {
    invokeMock.mockResolvedValue({
      enabled: true,
      path: "C:\\Users\\ASUS\\AppData\\Local\\Modbus Slave Simulator\\logs\\traffic-2026-05-26.jsonl",
    });

    await expect(getTrafficLogInfo()).resolves.toMatchObject({
      enabled: true,
    });

    expect(invokeMock).toHaveBeenCalledWith("get_traffic_log_info");
  });

  it("saves and opens project packages through Tauri", async () => {
    invokeMock
      .mockResolvedValueOnce({
        path: "E:\\bench\\pump.mbsim",
        name: "Pump bench",
        slaveCount: 1,
      })
      .mockResolvedValueOnce({
        path: "E:\\bench\\pump.mbsim",
        name: "Pump bench",
        slaveCount: 1,
      });

    await expect(
      saveProject("E:\\bench\\pump.mbsim", "Pump bench"),
    ).resolves.toMatchObject({ slaveCount: 1 });
    await expect(openProject("E:\\bench\\pump.mbsim")).resolves.toMatchObject({
      name: "Pump bench",
    });

    expect(invokeMock).toHaveBeenNthCalledWith(1, "save_project", {
      path: "E:\\bench\\pump.mbsim",
      name: "Pump bench",
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, "open_project", {
      path: "E:\\bench\\pump.mbsim",
    });
  });
});
