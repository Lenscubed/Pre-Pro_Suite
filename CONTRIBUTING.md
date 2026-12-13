# Contributing to Pre-Pro Suite

Thanks for helping. Bug reports, ideas, and fixes are all welcome through [issues](https://github.com/Lenscubed/Pre-Pro_Suite/issues) and pull requests.

## Rules Every Change Follows

- **No story generation.** The app never writes dialogue, action, scenes, shot ideas, or beats. Automation only labels, links, and formats what people wrote, and lands as suggestions a person accepts.
- **Every paperwork type has a full manual editor.** Automation fills it in; people can always build or change it by hand.
- **Simple by default.** The main users are students and small indie crews. Features for bigger productions go behind Advanced production tools and must not clutter the default screens. Explain industry terms in plain English the first time they appear.
- **Free for commercial productions.** Every dependency, model, font, and data file must allow use on films that make money, with no paid key or watermark: MIT, Apache 2.0, BSD, ISC, zlib, MPL 2.0, SIL OFL, and similar. `pnpm check-licenses` enforces this for code. Models are trained only on data the project has rights to, and users' scripts are never used for training.
- **Every desktop system.** Linux is the main platform, but nothing may be Linux-only: Windows and macOS build from the same code.
- **The Yjs documents are the source of truth.** The SQLite index is rebuilt from them; never store anything only in the index.

By contributing, you agree your work is licensed under the [Apache License 2.0](LICENSE), like the rest of the project.

## Layout

| Path | What it is |
| --- | --- |
| `crates/prepro-core` | Project folder, Yjs documents, catalog, SQLite index. No UI code. |
| `crates/prepro-pdf` | PDF output with Typst. |
| `crates/prepro-model` | The optional tagging model (llama.cpp). |
| `crates/prepro-sync` | Sync server (`prepro-server`), the app's sync client, and the phone view. |
| `server` | Dockerfile, Compose files, and the [hosting guide](server/README.md). |
| `src-tauri` | Desktop shell: Tauri commands over the crates above. |
| `src` | Svelte interface. `src/lib/api.ts` is the only bridge to the core; `src/lib/mock.ts` stands in for it in a browser. |
| `site` | The download page. |
| `scripts` | License check, license notices, version bumps, and build helpers. |

Keep `src/lib/types.ts` in step with the Rust types, and `src/lib/mock.ts` in step with the core's behavior. The default breakdown colors live in `crates/prepro-core/src/default_palette.json`, shared by Rust and the interface.

## Bundled Data and Fonts

| What | Where | License |
| --- | --- | --- |
| Word list for suggestions, derived from WordNet 3.0 | `crates/prepro-core/src/lexicon.tsv` (built by `scripts/build-lexicon.py`) | WordNet 3.0 license, see `crates/prepro-core/src/LEXICON-NOTICE.txt` |
| Atkinson Hyperlegible, Courier Prime (PDF output) | `crates/prepro-pdf/fonts/` | SIL Open Font License 1.1 |

`scripts/third-party.mjs` gathers every dependency's copyright notice and license into `static/third-party-licenses.txt` before each app build, and the app shows it under Settings → About.

## Online Services

The optional lookups use OpenStreetMap's Nominatim and Overpass servers and the US National Weather Service, under their usage policies. `services.json` in this repository can switch each lookup off for every copy of the app without an update, if a service asks us to stop or changes its terms. Set `"addresses"`, `"hospitals"`, or `"weather"` to `false` and push to `main`; apps pick it up within a few hours.

## Releases

Releases are built by the Release workflow (Actions → Release → Run workflow). It makes a draft release with every installer and the updater files; publishing the draft makes the installed apps offer the update.
