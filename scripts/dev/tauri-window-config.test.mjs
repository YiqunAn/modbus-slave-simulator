import { readFile } from "node:fs/promises";
import { describe, expect, it } from "vitest";

describe("Tauri startup window config", () => {
  it("keeps the main window hidden until the frontend is ready to reveal it", async () => {
    const config = JSON.parse(
      await readFile(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"),
    );

    expect(config.app.windows[0]).toMatchObject({
      backgroundColor: "#f8fafc",
      visible: false,
    });
  });

  it("allows the frontend to reveal the hidden main window", async () => {
    const capability = JSON.parse(
      await readFile(
        new URL("../../src-tauri/capabilities/default.json", import.meta.url),
        "utf8",
      ),
    );

    expect(capability.permissions).toContain("core:window:allow-show");
  });
});
