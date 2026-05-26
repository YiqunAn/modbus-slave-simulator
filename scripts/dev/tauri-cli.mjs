#!/usr/bin/env node

import { runDesktopDev } from "./desktop.mjs";
import { runTauriCli } from "./tauri-dev-config.mjs";

const [command, ...args] = process.argv.slice(2);

if (command === "dev") {
  runDesktopDev(args).catch((error) => {
    console.error(error);
    process.exit(1);
  });
} else {
  runTauriCli(command ? [command, ...args] : args)
    .then((code) => process.exit(code))
    .catch((error) => {
      console.error(error);
      process.exit(1);
    });
}
