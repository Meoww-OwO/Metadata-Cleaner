# Plan

Dense, ordered work list. Updated as work proceeds.

## 0. Environment and toolchain

- [x] Read project-code-standard references (style, architecture, planning, testing, build, git).
- [x] Read upstream szTheory/exifcleaner source (README, architecture, tokens, locales, adapter, exif domain, UI).
- [x] Confirm GPUI stable version is 0.3.0 (crates.io) and gpui_platform 0.3.0.
- [x] Confirm GPUI 0.3 probe compiles on x86_64-pc-windows-msvc (background cargo build).
- [x] Confirm `gpui_platform::application()` runs and opens a window on Windows (Rust 1.100.1).

## 1. Repository bootstrap (commit 1)

- [ ] `git init`, branch `dev`, remote `origin` = Metadata-Cleaner repo.
- [ ] Configure `user.name = OwO`, `user.email = tle294655@gmail.com`.
- [ ] Create `.gitignore`, `.gitattributes`, `.env.example`, `Makefile`, `README.md`, `DEVELOPMENT.md`.
- [ ] Wire workspace layout (single binary crate + library crate for testable core).
- [ ] Commit 1: scaffolding.

## 2. Design

- [ ] Layered Rust workspace: `crates/metaclean-core` (domain/engine/settings/i18n), `crates/metaclean-app` (GPUI UI + main).
- [ ] Diagram data flow: dropped paths -> classify -> bounded worker pool -> per-file clean -> events -> GPUI entity updates.
- [ ] Decisions: embedded assets via `include_dir`/`include_bytes`; i18n via embedded JSON; single binary via static assets + no external runtime.

## 3. Core crate modules (one commit each, with unit tests)

- [ ] `file_types`: supported extensions, category classification (image/media/document/raw).
- [ ] `settings`: schema, defaults, load/save (platform config dir), validation.
- [ ] `i18n`: embedded locale JSON, lookup, interpolation, language list, fallback to en.
- [ ] `path_safety`: CR/LF rejection, path normalization.
- [ ] `metadata_groups`: group classification of tags (camera, location, time, author, image, video, document, publishing, color profile, camera internals, other).
- [ ] `exif_clean`: clean raw tag map (drop computed/structural fields, normalize keys).
- [ ] `engine` trait + `native` fast-path cleaners (JPEG/PNG/WebP) + `pdf` cleaner + fallback generic.
- [ ] `pipeline`: bounded concurrency worker pool, per-file outcome, progress events, cancellation.
- [ ] E2E tests: deterministic + randomized.

## 4. GPUI app crate (one commit per module)

- [ ] `theme`: light/dark/system + custom accent color tokens.
- [ ] `assets`: embedded fonts, icons, logo.
- [ ] `components`: drop zone / empty state, file table with sort + expand + metadata diff, status bar, settings drawer, toast.
- [ ] `app state`: entity state, background tasks, file dialog, drag & drop, clipboard, reveal in file manager.
- [ ] Keyboard shortcuts (Ctrl+O, Ctrl+, Esc, etc.) and a11y basics.

## 5. Cross-platform release engineering

- [ ] Makefile `clean`, `build`, `test` targets; cross-platform targets.
- [ ] CI workflow for build matrix (windows x64, linux x64, macos arm64/x64).
- [ ] Single binary verification: `cargo build --release` and asset audit.
- [ ] README/DEVELOPMENT docs final.

## 6. Git workflow

- [ ] Push `dev`, open PR to `main`, review, merge, push.
