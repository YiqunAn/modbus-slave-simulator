import { describe, expect, it } from "vitest";
import { createServer } from "node:net";
import {
  buildTauriDevOverride,
  pickLocalViteUrl,
  reserveFreePort,
} from "./tauri-dev-config.mjs";

describe("Tauri dev configuration", () => {
  it("builds a dev override that points Tauri at the already-running Vite server", () => {
    const override = JSON.parse(
      buildTauriDevOverride("http://127.0.0.1:43210/"),
    );

    expect(override.build.devUrl).toBe("http://127.0.0.1:43210");
    expect(override.build.beforeDevCommand).toContain("process.exit(0)");
  });

  it("prefers a loopback Vite URL from resolved server URLs", () => {
    const url = pickLocalViteUrl({
      local: ["http://127.0.0.1:41000/", "http://localhost:41000/"],
      network: ["http://192.168.1.10:41000/"],
    });

    expect(url).toBe("http://127.0.0.1:41000");
  });

  it("reserves a loopback port until it is released", async () => {
    const reservation = await reserveFreePort("127.0.0.1");

    await expect(
      new Promise((resolve, reject) => {
        const server = createServer();
        server.once("error", reject);
        server.listen(reservation.port, "127.0.0.1", () => {
          server.close(() => resolve(undefined));
        });
      }),
    ).rejects.toMatchObject({ code: "EADDRINUSE" });

    await reservation.close();
  });
});
