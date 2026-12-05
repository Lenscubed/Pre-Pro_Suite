# Pre-Pro Suite

Film pre-production paperwork, linked together. Scripts, breakdown sheets, department lists, stripboards, shot lists, call sheets and storyboards all read from one shared set of records, so a prop tagged once in the script shows up everywhere it belongs.

Built first for student productions and solo indie filmmakers. Free and open source under the [Apache License 2.0](LICENSE), and free to use on productions that make money.

**Ground rule:** the app never writes story content. It stores, links and labels what people write, and every automated suggestion is something a person accepts or rejects.

## Status

Done so far, following the [roadmap](https://claude.ai/artifact/9q4x6JhdEPSGcf7sBnbWXS):

- **Phase 0–1:** project folder of Yjs documents, script import (Fountain and Final Draft), the screenplay editor, breakdown tag suggestions, breakdown sheets, department lists and PDFs.
- **Phase 2:** stripboard and shooting schedule, cast, crew and locations, call sheets, shot lists and equipment lists, each with a PDF.
- **Phase 3 (in progress):** working together. Sync through a self-hosted server (from the producer's laptop or in Docker) or a shared folder, per-person access checked by the server, invite links, and a read-only phone view of the call sheet. See the [hosting guide](server/README.md).

## Working together

There is no official online service. A production connects its own computers: one laptop hosts, or the production runs the sync server itself, or everyone shares a synced folder. The [hosting guide](server/README.md) walks through each.

## Platforms

Linux first; Windows and macOS from the same code through [Tauri 2](https://v2.tauri.app). Chromebooks run the Linux build in ChromeOS's Linux environment.

## Develop

Requirements: Rust (stable), Node 22+, pnpm, and on Linux the WebKitGTK development packages:

```sh
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libsoup-3.0-dev
```

Then:

```sh
pnpm install
pnpm tauri dev        # run the desktop app
pnpm dev              # run the UI alone in a browser, with an in-memory stand-in for the core
```

Checks, all run in CI:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
pnpm check && pnpm test
pnpm check-licenses         # fails if any dependency could block commercial productions
```

## Layout

| Path | What it is |
| --- | --- |
| `crates/prepro-core` | Project folder, Yjs documents, catalog, SQLite index. No UI code. |
| `crates/prepro-pdf` | PDF output with Typst. |
| `crates/prepro-sync` | Sync server (`prepro-server`), the app's sync client, and the phone view. |
| `server` | Dockerfile, Compose files and the hosting guide. |
| `src-tauri` | Desktop shell: Tauri commands over `prepro-core` and `prepro-sync`. |
| `src` | Svelte UI. `src/lib/api.ts` is the only bridge to the core. |
| `scripts/check-licenses.mjs` | Dependency license gate. |

## A project on disk

```text
My Film/
  project.prepro.json   title, breakdown palette, list of documents
  docs/<uuid>.yjs       one Yjs document per piece of paperwork
  blobs/<sha256>        images and PDFs, stored once by content hash
  .index/index.sqlite   query index, safe to delete
  .device/              this computer's identity and sync settings; never synced
```

Copy the folder to back up or move the whole production.

## Licensing rule for contributions

Every dependency, model, font and training file must allow use on commercial productions with no paid key or watermark: MIT, Apache 2.0, BSD, ISC, zlib, MPL 2.0 or SIL OFL and similar. `pnpm check-licenses` enforces this for code. Models are trained only on data the project has rights to; users' scripts are never used for training.

### Bundled data and fonts

| What | Where | License |
| --- | --- | --- |
| Word list for suggestions, derived from WordNet 3.0 | `crates/prepro-core/src/lexicon.tsv` (built by `scripts/build-lexicon.py`) | WordNet 3.0 license, see `crates/prepro-core/src/LEXICON-NOTICE.txt` |
| Atkinson Hyperlegible, Courier Prime (PDF output) | `crates/prepro-pdf/fonts/` | SIL Open Font License 1.1 |
