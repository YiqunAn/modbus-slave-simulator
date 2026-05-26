import { spawn } from "node:child_process";
import { createServer } from "node:net";

export function normalizeDevUrl(url) {
  return url.replace(/\/$/, "");
}

export function buildTauriDevOverride(devUrl) {
  return JSON.stringify({
    build: {
      beforeDevCommand: 'node -e "process.exit(0)"',
      devUrl: normalizeDevUrl(devUrl),
    },
  });
}

export function pickLocalViteUrl(resolvedUrls) {
  const candidates = [
    ...(resolvedUrls?.local ?? []),
    ...(resolvedUrls?.network ?? []),
  ];
  const preferred =
    candidates.find((url) => url.includes("127.0.0.1")) ??
    candidates.find((url) => url.includes("localhost")) ??
    candidates[0];

  if (!preferred) {
    throw new Error("Vite did not report a dev server URL.");
  }

  return normalizeDevUrl(preferred);
}

export function pnpmCommand() {
  return process.platform === "win32" ? "pnpm.cmd" : "pnpm";
}

function quoteWindowsArg(arg) {
  return /[\s"]/.test(arg) ? `"${arg.replaceAll('"', '\\"')}"` : arg;
}

export function reserveFreePort(host) {
  const server = createServer();

  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, host, () => {
      const address = server.address();
      if (!address || typeof address === "string") {
        reject(new Error("Could not reserve a TCP port."));
        return;
      }

      resolve({
        port: address.port,
        close: () =>
          new Promise((closeResolve, closeReject) => {
            server.close((error) =>
              error ? closeReject(error) : closeResolve(undefined),
            );
          }),
      });
    });
  });
}

export function runTauriCli(args) {
  return new Promise((resolve, reject) => {
    const command =
      process.platform === "win32" ? process.env.ComSpec ?? "cmd.exe" : pnpmCommand();
    const commandArgs =
      process.platform === "win32"
        ? [
            "/d",
            "/s",
            "/c",
            [pnpmCommand(), "exec", "tauri", ...args]
              .map(quoteWindowsArg)
              .join(" "),
          ]
        : ["exec", "tauri", ...args];
    const child = spawn(command, commandArgs, {
      stdio: "inherit",
      shell: false,
    });

    child.on("error", reject);
    child.on("exit", (code) => resolve(code ?? 0));
  });
}
