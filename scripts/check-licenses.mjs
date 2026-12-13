#!/usr/bin/env node
// Fails the build if any shipped dependency has a license that could stop a
// production from using the app on a film that makes money, or that needs a
// paid key or a watermark. See "Licensing and commercial use" in the plan.
//
// Checks Rust crates (cargo metadata) and the UI's production npm packages.

import { execFileSync } from "node:child_process";

const ALLOWED = new Set([
  "MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause",
  "ISC", "Zlib", "0BSD", "Unlicense", "CC0-1.0", "Unicode-3.0", "Unicode-DFS-2016", "BSL-1.0",
  "OFL-1.1", "MPL-2.0", "CDLA-Permissive-2.0", "Python-2.0", "BlueOak-1.0.0",
]);
// Our own crates and packages are not third-party dependencies.
const OWN = new Set(["pre-pro-suite", "prepro-core", "prepro-pdf", "prepro-sync"]);

function allowed(expr) {
  if (!expr) return false;
  const e = expr.replace(/[()]/g, " ").replace(/\s+/g, " ").trim();
  // Any OR-branch may satisfy; every AND-part of that branch must be allowed.
  return e.split(/ OR |\s*\/\s*/).some((branch) =>
    branch.split(/ AND /).every((part) => ALLOWED.has(part.trim())),
  );
}

const problems = [];

const meta = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--quiet"], { encoding: "utf8", maxBuffer: 1 << 28 }),
);
let crates = 0;
for (const p of meta.packages) {
  if (OWN.has(p.name)) continue;
  crates++;
  if (!allowed(p.license)) problems.push(`crate ${p.name} ${p.version}: ${p.license ?? "no license field"}`);
}

const npm = JSON.parse(execFileSync("pnpm", ["licenses", "list", "--prod", "--json"], { encoding: "utf8", shell: process.platform === "win32" }));
let pkgs = 0;
for (const [license, list] of Object.entries(npm)) {
  for (const p of list) {
    pkgs++;
    if (!allowed(license)) problems.push(`npm ${p.name}: ${license}`);
  }
}

if (problems.length) {
  console.error(`License check failed for ${problems.length} dependencies:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`License check passed: ${crates} crates and ${pkgs} npm packages.`);
