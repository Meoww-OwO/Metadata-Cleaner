# Plan

Dense, ordered work list. Kept current with the implemented state.

## 0. Environment and toolchain

- [x] Read project-code-standard references (style, architecture, planning, testing, build, git).
- [x] Read upstream szTheory/exifcleaner source (README, architecture, tokens, locales, adapter, exif domain, UI).
- [x] Confirm GPUI stable version is 0.3.0 (crates.io) and gpui_platform 0.3.0.
- [x] Confirm GPUI 0.3 probe compiles on x86_64-pc-windows-msvc.
- [x] Confirm `gpui_platform::application()` runs and opens a window on Windows (Rust 1.100.1).

## 1. Repository bootstrap

- [x] `git init`, branch `dev`, remote `origin` = Metadata-Cleaner repo.
- [x] Configure `user.name = OwO`, `user.email = tle294655@gmail.com`.
- [x] Create `.gitignore`, `.gitattributes`, `.env.example`, `Makefile`, `README.md`, `DEVELOPMENT.md`.
- [x] Wire workspace layout (binary crate + core library crate).
- [x] Commit scaffolding.

## 2. Design

- [x] Layered Rust workspace: `crates/metaclean-core`, `crates/metaclean-app`.
- [x] Data flow: dropped paths -> classify -> bounded worker pool -> per-file clean -> events -> GPUI entity updates.
- [x] Embedded assets via `include_bytes!`; i18n via embedded JSON; single binary with no external runtime.

## 3. Core crate modules

- [x] `file_types`: supported extensions, category classification (image/media/document/raw).
- [x] `settings`: schema, defaults, load/save (platform config dir), validation.
- [x] `i18n`: embedded locale JSON, lookup, interpolation, language list, fallback to en.
- [x] `path_safety`: CR/LF rejection, path normalization.
- [x] `metadata_diff`: friendly group classification of tags.
- [x] `engine` dispatch + native cleaners:
  - [x] JPEG (APPn/COM stripping, minimal 26-byte orientation EXIF, ICC preservation).
  - [x] PNG (eXIf/tEXt/zTXt/iTXt/tIME/XMP removal, ICCP/pHYs preservation).
  - [x] WebP (EXIF/XMP/C2PA removal, VP8X flags, collapse to simple WebP).
  - [x] GIF (comment/plain-text/XMP/unknown app extensions, ICC optional).
  - [x] ISO BMFF (HEIC/HEIF/AVIF items via iinf/iloc/iref, MP4/MOV udta/meta/ilst, XMP uuid, QuickTime dates).
  - [x] PDF (info/catalog metadata rewrite, refuses encrypted documents).
  - [x] BMP (header/palette validation, strips trailing data after pixel array).
  - [x] SVG (strips comments, XML metadata, title, and description nodes).
  - [x] TIFF (endian-aware IFD rebuild, optional orientation/ICC/resolution preservation).
  - [ ] RAW, AVI, WMV: refused with explicit unsupported outcome.
- [x] `pipeline`: bounded concurrency worker pool, per-file outcome, progress events, cancellation.
- [x] E2E tests: deterministic fixtures + randomized batches.

## 4. GPUI app crate

- [x] `theme`: light/dark/system + custom accent color tokens, default `#007AFF` matching upstream.
- [x] `assets`: embedded fonts, icons, brand mark; all SVG icons receive explicit tint colors.
- [x] `components`: drop zone / empty state, file table with sort + expand + metadata diff + progress panel, status bar with spinner and sweep bar, settings drawer (appearance, accent swatches, hex input + Apply, presets + custom thread stepper, language menu, toggles), animated toast, drop overlay.
- [x] `app state`: entity state, background tasks, file dialog, drag & drop, clipboard, reveal in file manager.
- [x] Multi-drop: each drop starts an independent batch; all batches drain per tick and cancel together.
- [x] Keyboard shortcuts (open files, open folder, close overlay, clear, HexField editing actions, Enter submits hex).
- [x] Fix drawer click-through with `occlude()`.
- [x] Hide terminal/console window on Windows launch.
- [x] Screenshot harness (`tests/shots.rs`, `test-support` feature) renders 12 UI states for visual verification.
- [x] Brand mark redrawn from the upstream ExifCleaner broom symbol with light/dark SVG variants.
- [x] Application icon (broom in teal circle) embedded as window icon on Linux and resource ID 1 on Windows.
- [x] Theme palette derived from a neutral base plus the active accent; dark background follows the accent.
- [x] Settings drawer anchored to the right edge with `ease_out_quint` slide animation.
- [x] Hex input updates the accent live as valid colors are typed; invalid input reverts on close.
- [x] All em dashes in locale strings replaced with ASCII hyphens.
- [x] Vertical overlay scrollbar on the file list driven by `ListState` metrics, draggable.
- [x] Windows GUI subsystem in release builds so no console window appears.
- [x] Release packaging: Windows x64/x86/arm64 setup + portable, Linux deb/rpm/AppImage, macOS x64/arm64 dmg via `.github/workflows/release.yml`.

## 5. Cross-platform release engineering

- [x] Makefile `clean`, `build`, `build-release`, `test`, `clippy`, `check` targets.
- [x] CI workflow for build matrix (windows-latest, ubuntu-latest, macos-latest).
- [ ] Single binary verification: `cargo build --release` and asset audit on each platform.
- [x] README/DEVELOPMENT/PLAN docs current.

## 6. Git workflow

- [ ] Push `dev`, open PR to `main`, review, merge, push `main`.
