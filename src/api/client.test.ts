import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { createTcpSlave, getSlaveCount } from "./client";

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
});
