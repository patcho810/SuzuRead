# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Repository layout

The working directory is `d:\MyProject\SuzuRead`, but **all real project code lives one level down in `SuzuRead/`** (i.e. `d:\MyProject\SuzuRead\SuzuRead\`). Run every build/test/dev command from that inner directory. The planning log lives at `SuzuRead/log/`.

SuzuRead is a Tauri 2 desktop app for immersive foreign-language reading + active language learning. It is a Cargo workspace (3 members) with a Vue 3 frontend:

- `crates/srpkg-core/` — the `.srpkg` format definition + read/write/validate. Shared by both the app and the CLI so packing and runtime agree on the format. Contains no Tauri/DB code.
- `src-tauri/` — the Tauri application (Rust backend): commands, SQLite/db, state, migrations, capabilities.
- `tools/srpkg-cli/` — `srpkg pack` command-line packer; depends on `srpkg-core`.
- `src/` — Vue 3 frontend (`main.ts`, `App.vue`, `router/`, `stores/` Pinia, `api/` invoke wrappers, `features/{library,reader,translate,learn,history,settings}/`, `types/`).

## Commands

All from the inner `SuzuRead/` directory. The frontend uses **pnpm**.

- `pnpm tauri dev` — run the full app (starts Vite on fixed port 1420, then the Tauri shell).
- `pnpm build` — frontend typecheck + build: runs `vue-tsc --noEmit` then `vite build`. Use `pnpm exec vue-tsc --noEmit` for a typecheck-only pass.
- `pnpm dev` — Vite only (rarely useful alone; the app needs the Tauri shell).
- `cargo build` — build the whole Rust workspace (run from `SuzuRead/`, resolves the root `Cargo.toml`).
- `cargo test` — run all Rust tests. `srpkg-core` holds the meaningful suite (validate + segment). Single test: `cargo test -p srpkg-core split_sentences` (filters by name substring).
- `cargo run -p srpkg-cli -- pack <input_dir> -o <output.srpkg>` — pack a package. It self-checks the output via `SafeZipReader` + `validate::full_check` before exiting.

Rebuild the demo package after format changes: `cargo run -p srpkg-cli -- pack samples/demo -o samples/demo.srpkg`.

## The `.srpkg` format (spec 2.0)

A `.srpkg` is a ZIP containing `manifest.json` + `content/*.json` chapters + `assets/`. The format is the contract between the CLI (producer) and the app (consumer); both go through `srpkg-core`. The canonical definition is `crates/srpkg-core/src/manifest.rs` — read it before touching anything format-related.

Structure: a chapter has `blocks`; a text block (`paragraph`/`heading`/`note`) carries `sentences: Vec<Sentence>`, each `Sentence { id, text, tokens, translation }`. An image block carries `image: Option<ImagePayload>` (and a block-level `translation` for the caption) with empty `sentences`. Text-vs-image is mutually exclusive, enforced at runtime by `validate::check_block_shape`.

Format invariants (enforced in `validate.rs`, tested there):
- **Token `s`/`e` offsets are UTF-16 code-unit indices** relative to the containing `Sentence.text` (matches JS `String` indexing). Validation checks `0 <= s < e <= utf16_len`, endpoints land on char boundaries (never split a surrogate pair), `decode_utf16(s..e) == surface`, and tokens are ascending / non-overlapping.
- Block-level alignment: `block.id` is the stable cross-language alignment key; sentence ids must be unique within a chapter.
- `SPEC_VERSION = "2.0"`; `is_spec_supported` matches on the **major** version only.

The CLI accepts two input shapes per chapter JSON: one with `blocks` (author-written full sentence layer, used as-is) and one with `paragraphs` (raw text, auto-split via `srpkg_core::segment::split_sentences`, tokens/translation left empty). `split_sentences` is pure punctuation scanning (CJK + Latin terminators, quote/bracket depth tracking, abbreviation table) — it is **not** tokenization and needs no dictionary.

When the format changes, update all three sides together: `manifest.rs`, the frontend mirror `src/types/srpkg.ts`, and `validate.rs` tests, then re-pack `samples/demo`. (Note: `src/types/srpkg.ts` is currently hand-maintained and must be kept in sync manually.)

## Security model — hard constraints

These are load-bearing invariants, not preferences. Violating them is a bug.

- **Frontend has zero direct file/DB/network access.** No `sql:*` / `fs:*` / `http:*` / `store:*` / `shell:*` capabilities are enabled. Everything goes through `invoke` → Tauri commands in `src-tauri/src/commands/`. DB access is Rust-only (`sqlx::SqlitePool`); AI HTTP will be Rust `reqwest`; settings persist in a SQLite table (no tauri-plugin-store).
- **`.srpkg` is untrusted input.** Every read must go through `SafeZipReader` (`crates/srpkg-core/src/reader.rs`), which rejects path escapes (absolute paths, `..`, backslashes, drive letters, control chars via `sanitize_entry_name`) and guards against zip bombs by counting bytes while decompressing with `Read::take(limit+1)` — it never trusts the header's uncompressed size. Limits live in `limits.rs`. Any packaged path (including `image.src`) must pass `sanitize_entry_name`.
- **DB identity vs. package identity.** The DB primary key is `library_id` (server-generated UUID v4). The manifest's own id is stored only as `manifest_package_id` (untrusted, source-tag only) so a malicious package can't forge an id to overwrite another book's progress/history. Dedup is by SHA-256 `checksum` (`sha256_hex`).
- **Import never leaks filesystem paths to the frontend.** Rust drives the whole flow: `app.dialog().file()` picks the path Rust-side, the package is copied into `app_data_dir/packages/<library_id>.srpkg`, and the frontend only ever receives `library_id`. The dialog plugin is Rust-side only (no dialog capability).

## App wiring

`src-tauri/src/lib.rs` `run()`: on setup, resolves `app_data_dir`, calls `db::init_pool` (creates the SQLite file, WAL mode, runs `sqlx::migrate!("./migrations")`), then `manage(AppState)`. `AppState` currently holds only the `SqlitePool` (AI/lang registries are wired in later milestones). Commands are registered in the `invoke_handler!` block; matching frontend wrappers live in `src/api/`.

Migrations are in `src-tauri/migrations/` and run automatically at startup.

## Project status & plan

This is a 6-week MVP built in milestones (W1–W6): W1 scaffold, W2 srpkg-core + CLI + import + LibraryView, W3 ReaderView, W4 AI provider abstraction, W5 selection translation, W6 CLI polish. The full plan is in `SuzuRead/log/tauri2-vue3-ts-rust-ai-ai-sprightly-cascade.md`. Code comments tag deferred work by milestone (e.g. "留 W6", "W4 接入"). W2 is complete and the format has been bumped to spec 2.0; W3 (ReaderView) is the current focus.

This is not a git repository.
