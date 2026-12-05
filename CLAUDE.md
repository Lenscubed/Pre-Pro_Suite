# Working on Pre-Pro Suite

- Never add features that generate story content (dialogue, action, scenes, shot ideas, beats). Automation only labels, links and formats what people wrote, and lands as suggestions a person accepts.
- Every paperwork type needs a full manual editor; automation fills it, people can always build or override it by hand.
- Primary users are student and solo indie crews who are not technical. Pro-only features stay behind settings and must not clutter the default UI. Explain industry terms in plain English the first time they appear.
- Dependencies must pass `pnpm check-licenses` (commercial productions must be able to use the app freely). No tldraw, no Llama or Gemma weights, no models trained on data we lack rights to.
- Linux is the primary platform, but nothing may be Linux-only: Windows and macOS build from the same code.
- The Yjs documents in `docs/` are the source of truth; the SQLite index is disposable and rebuilt from them. Never store anything only in the index.
- Keep `src/lib/types.ts` in sync with the Rust types, and `src/lib/mock.ts` in sync with core behavior.
- The default breakdown palette lives in `crates/prepro-core/src/default_palette.json`, shared by Rust and the UI.
