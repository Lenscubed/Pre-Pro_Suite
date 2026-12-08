// Before Tauri bundles the app: copies llama.cpp's libraries and compute
// modules (built into <target>/<profile>/llama-libs by crates/prepro-model)
// into src-tauri/llama-libs, which the Linux and Windows installers ship.
// Macs link llama.cpp into the program, so there is nothing to copy there.
import { cpSync, existsSync, mkdirSync, readdirSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const dest = join(root, "src-tauri", "llama-libs");
rmSync(dest, { recursive: true, force: true });
mkdirSync(dest, { recursive: true });

const target = resolve(root, process.env.CARGO_TARGET_DIR || "target");
const candidates = [join(target, "release", "llama-libs")];
if (existsSync(target)) {
  for (const t of readdirSync(target)) candidates.push(join(target, t, "release", "llama-libs"));
}
const found = candidates
  .filter((d) => existsSync(d) && readdirSync(d).length > 0)
  .sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs);

if (process.platform === "darwin" || process.arch !== "x64") {
  // Macs and ARM computers link llama.cpp into the program.
  console.log("llama-libs: not needed here");
} else if (found.length === 0) {
  console.error("llama-libs: no built libraries found; build the app in release mode first");
  process.exit(1);
} else {
  for (const f of readdirSync(found[0])) cpSync(join(found[0], f), join(dest, f));
  console.log(`llama-libs: copied ${readdirSync(dest).length} files from ${found[0]}`);
}
