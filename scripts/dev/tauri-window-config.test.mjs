import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";

describe("Tauri startup window config", () => {
  it("shows the main window immediately against the startup shell background", async () => {
    const config = JSON.parse(
      await readFile(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
    );

    expect(config.app.windows[0]).toMatchObject({
      backgroundColor: "#f8fafc",
      visible: true,
    });
  });

  it("does not wait on frontend IPC to reveal the main window", async () => {
    const capability = JSON.parse(
      await readFile(
        new URL("../../src-tauri/capabilities/default.json", import.meta.url),
        "utf8",
      ),
    );

    expect(capability.permissions).not.toContain("core:window:allow-show");
  });
});
