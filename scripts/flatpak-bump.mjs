// Points the Flatpak manifest at a published release: `pnpm flatpak-bump 0.2.0`.
// Downloads that release's .deb files to work out their checksums, then
// updates the manifest and adds the release to the store listing.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

const v = process.argv[2];
if (!/^\d+\.\d+\.\d+$/.test(v ?? "")) {
  console.error("Usage: pnpm flatpak-bump 0.2.0");
  process.exit(1);
}
const dir = "packaging/flatpak";
const manifest = `${dir}/io.github.lenscubed.PreProSuite.yml`;
const metainfo = `${dir}/io.github.lenscubed.PreProSuite.metainfo.xml`;

let text = readFileSync(manifest, "utf8");
for (const arch of ["amd64", "arm64"]) {
  const url = `https://github.com/Lenscubed/Pre-Pro_Suite/releases/download/v${v}/Pre-Pro.Suite_${v}_${arch}.deb`;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`couldn't download ${url} (${res.status}); is v${v} published?`);
  const sha = createHash("sha256").update(Buffer.from(await res.arrayBuffer())).digest("hex");
  const pattern = new RegExp(`url: \\S+_${arch}\\.deb\\n(\\s+)sha256: \\w+`);
  if (!pattern.test(text)) throw new Error(`no ${arch} .deb in ${manifest}`);
  text = text.replace(pattern, `url: ${url}\n$1sha256: ${sha}`);
}
writeFileSync(manifest, text);

const info = readFileSync(metainfo, "utf8");
if (!info.includes(`version="${v}"`)) {
  const today = new Date().toISOString().slice(0, 10);
  writeFileSync(metainfo, info.replace("<releases>", `<releases>\n    <release version="${v}" date="${today}" />`));
}
console.log(`Flatpak now builds ${v}. Commit, then copy both files into the Flathub repo.`);
