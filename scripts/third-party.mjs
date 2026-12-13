#!/usr/bin/env node
// Writes static/third-party-licenses.txt: the copyright notices and license
// texts of everything the app ships (Rust crates, the UI's npm packages,
// bundled fonts and word lists). MIT, BSD, Apache, and most other licenses
// ask that these travel with every copy, so the app shows this file under
// Settings → About. Runs before every app build; the file isn't committed.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const OWN = new Set(["pre-pro-suite", "prepro-core", "prepro-pdf", "prepro-sync", "prepro-model"]);
const LICENSE_FILE = /^(licen[cs]e|copying|notice|copyright)([-._].*)?$/i;

/** The license and notice files in a package folder, in a stable order. */
function licenseTexts(dir) {
  if (!existsSync(dir)) return [];
  const here = readdirSync(dir, { withFileTypes: true })
    .filter((f) => f.isFile() && LICENSE_FILE.test(f.name))
    .map((f) => join(dir, f.name));
  // Crates that wrap C/C++ code keep its license beside the sources.
  const vendored = ["llama.cpp/LICENSE"].map((f) => join(dir, f)).filter((f) => existsSync(f));
  return [...here.sort(), ...vendored]
    .map((file) => readFileSync(file, "utf8").replace(/\r\n/g, "\n").trim())
    .filter(Boolean);
}

/** texts → packages that carry exactly those texts, so shared licenses print once. */
const groups = new Map();
const noFile = [];
function add(label, license, dir) {
  const texts = licenseTexts(dir);
  if (!texts.length) {
    noFile.push(`${label} (${license ?? "no license field"})`);
    return;
  }
  const body = texts.join("\n\n-----\n\n");
  const key = createHash("sha256").update(body).digest("hex");
  if (!groups.has(key)) groups.set(key, { body, names: [], license });
  groups.get(key).names.push(label);
}

const meta = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--quiet"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 28,
  }),
);
let crates = 0;
for (const p of meta.packages) {
  if (OWN.has(p.name)) continue;
  crates++;
  add(`${p.name} ${p.version}`, p.license, dirname(p.manifest_path));
}

const npm = JSON.parse(
  // pnpm is a .cmd script on Windows, which only a shell can start.
  execFileSync("pnpm", ["licenses", "list", "--prod", "--json"], { cwd: root, encoding: "utf8", shell: process.platform === "win32" }),
);
let pkgs = 0;
for (const [license, list] of Object.entries(npm)) {
  for (const p of list) {
    pkgs++;
    add(`${p.name} ${p.versions.join(", ")}`, license, p.paths[0]);
  }
}

// Bundled files that aren't packages.
const extra = [
  ["Atkinson Hyperlegible font (PDFs)", "crates/prepro-pdf/fonts/AtkinsonHyperlegible-OFL.txt"],
  ["Courier Prime font (PDFs)", "crates/prepro-pdf/fonts/CourierPrime-OFL.txt"],
  ["Word list for tag suggestions, from WordNet 3.0", "crates/prepro-core/src/LEXICON-NOTICE.txt"],
].map(([what, file]) => `${what}\n\n${readFileSync(join(root, file), "utf8").trim()}`);

// Full texts for packages that name a license but ship no file.
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;
const BSD3 = `Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;
const standard = [
  ["MIT License", MIT],
  ["BSD 3-Clause License", BSD3],
  ["Apache License 2.0", readFileSync(join(root, "LICENSE"), "utf8").trim()],
];

const rule = "\n\n" + "=".repeat(72) + "\n\n";
const sorted = [...groups.values()].sort((a, b) => a.names[0].localeCompare(b.names[0]));
const header = [
  "Pre-Pro Suite: open source licenses",
  "",
  "Pre-Pro Suite is free and open source under the Apache License 2.0.",
  "It is built on the work of the projects below. Each one's copyright",
  "notice and license follow, as their licenses ask.",
  "",
  "The optional tagging model (IBM Granite 4.1 3B) is a separate download",
  "under the Apache License 2.0: https://huggingface.co/ibm-granite",
  "Map searches use data © OpenStreetMap contributors, available under the",
  "Open Database License: https://www.openstreetmap.org/copyright",
].join("\n");
const out = [
  header,
  rule.trim(),
  ...extra.flatMap((e) => [e, rule.trim()]),
  sorted.map((g) => `${g.names.join("\n")}\n\n${g.body}`).join(rule),
  ...(noFile.length
    ? [
        rule.trim(),
        `These ship no license file; each is under the license named, whose text follows:\n\n${noFile.join("\n")}`,
        ...standard.flatMap(([name, text]) => [rule.trim(), `${name}\n\n${text}`]),
      ]
    : []),
].join("\n\n");

mkdirSync(join(root, "static"), { recursive: true });
writeFileSync(join(root, "static/third-party-licenses.txt"), out + "\n");
console.log(
  `Wrote static/third-party-licenses.txt: ${crates} crates, ${pkgs} npm packages, ${groups.size} license texts (${Math.round(out.length / 1024)} KB).`,
);
