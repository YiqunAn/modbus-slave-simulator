#!/usr/bin/env node

import { createServer } from "vite";
import { rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { tmpdir } from "node:os";
import {
  buildTauriDevOverride,
  pickLocalViteUrl,
  reserveFreePort,
  runTauriCli,
} from "./tauri-dev-config.mjs";

export async function runDesktopDev(extraArgs = process.argv.slice(2)) {
  const host = "127.0.0.1";
  const reservation = await reserveFreePort(host);
  const port = reservation.port;
  await reservation.close();

  const server = await createServer({
    clearScreen: false,
    server: {
      host,
      port,
      strictPort: true,
    },
  });

  await server.listen();
  const devUrl = pickLocalViteUrl(server.resolvedUrls);
  const configPath = join(tmpdir(), `modbus-tauri-dev-${process.pid}.json`);
  await writeFile(configPath, buildTauriDevOverride(devUrl), "utf8");
  console.log(`[desktop:dev] Vite is listening on ${devUrl}`);

  const shutdown = async (exitCode = 0) => {
    await rm(configPath, { force: true });
    await server.close();
    process.exit(exitCode);
  };

  process.once("SIGINT", () => void shutdown(130));
  process.once("SIGTERM", () => void shutdown(143));

  const exitCode = await runTauriCli([
    "dev",
    "--config",
    configPath,
    ...extraArgs,
  ]);
  await shutdown(exitCode);
}

if (import.meta.url === `file:///${process.argv[1]?.replaceAll("\\", "/")}`) {
  runDesktopDev().catch((error) => {
    console.error(error);
    process.exit(1);
  });
}
