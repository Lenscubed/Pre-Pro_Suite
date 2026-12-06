// Sets the app's version everywhere it is written: `pnpm bump 0.7.0`.
import { readFileSync, writeFileSync } from "node:fs";

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(v ?? "")) {
  console.error("Usage: pnpm bump 0.7.0");
  process.exit(1);
}
const edit = (file, from, to) => {
  const text = readFileSync(file, "utf8");
  const next = text.replace(from, to);
  if (next === text) throw new Error(`no version found in ${file}`);
  writeFileSync(file, next);
};
edit("package.json", /"version": "[^"]+"/, `"version": "${v}"`);
edit("src-tauri/tauri.conf.json", /"version": "[^"]+"/, `"version": "${v}"`);
edit("Cargo.toml", /^version = "[^"]+"/m, `version = "${v}"`);
console.log(`Version is now ${v}. Update release-notes.md and commit; after merging to main, run the Release workflow.`);
