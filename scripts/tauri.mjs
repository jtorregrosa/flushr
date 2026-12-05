// Runs the Tauri CLI from `ui/` against the app crate, which holds tauri.conf.json.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const result = spawnSync("pnpm", ["exec", "tauri", ...process.argv.slice(2)], {
  cwd: path.join(root, "ui"),
  stdio: "inherit",
  shell: process.platform === "win32",
  env: {
    ...process.env,
    TAURI_APP_PATH: path.join(root, "crates", "flushr-app"),
  },
});
process.exit(result.status ?? 1);
