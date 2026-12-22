# Development Guide

This document explains how Metaclean is structured, why the important decisions were made, and where to add new code safely.

## Repository layout

```
Cargo.toml                     workspace manifest, shared dependency versions
Makefile                       cross-platform entry points: clean, build, test
crates/
    metaclean-core/            domain and engine logic, no UI dependencies
        src/
            file_types.rs      supported extensions and category classification
            settings.rs        settings schema, defaults, load and save
            i18n.rs            embedded locale loading and interpolation
            metadata_diff.rs   before/after diff grouping for the UI
            path_safety.rs     validation for paths crossing protocol boundaries
            outcome.rs         status, outcome, and failure model
            intake.rs          file and folder intake classification
            pipeline.rs        bounded-concurrency worker pool
            engine/            native cleaners and dispatch
                mod.rs         engine selection, atomic write, verification
                jpeg.rs        JPEG segment walker + minimal EXIF rebuild
                png.rs         PNG chunk walker (eXIf, tEXt, zTXt, iTXt, ...)
                webp.rs        RIFF WebP chunk walker + VP8X flag patching
                gif.rs         GIF block walker (comments, XMP, ICC)
                isobmff.rs     ISO BMFF boxes + HEIF/AVIF item tables
                pdf.rs         PDF info/catalog metadata rewrite
                bmp.rs         BMP header, palette, and trailing data handling
                svg.rs         SVG XML comment, metadata, title, and desc stripping
                tiff.rs        TIFF IFD rebuild with orientation, profile, and resolution handling
                xmp.rs         lightweight XMP leaf extraction
        assets/
            locales/           translation JSON files, embedded at compile time
            languages.json     language display names, embedded at compile time
    metaclean-app/             GPUI desktop application (binary: metaclean)
        assets/                embedded brand mark and Inter font files
        src/
            main.rs            application entry point and window setup
            app.rs             root view state and orchestration
            theme.rs           appearance modes and design tokens
            assets.rs          embedded fonts, icons, and images
            i18n.rs            reactive locale state
            rows.rs            row model, natural sort, formatting
            components/        view builders for each screen region
                empty_state.rs drop zone and choose buttons
                file_table.rs  file rows, sort, expansion, metadata diff
                status_bar.rs  progress summary and settings button
                settings_drawer.rs appearance, language, accent color, performance, and preset toggles
                hex_input.rs   inline hex field with editing actions and validation
                scroll_bar.rs  vertical overlay scrollbar for the file list
                toast.rs       transient notifications
    packaging/             release packaging scripts and templates (Inno Setup, deb, rpm, AppImage, dmg)
```

## Architecture

Data flows in one direction through the layers:

```
drag and drop / file dialog
            |
            v
      intake classifier  (file_types, dir walk)
            |
            v
      pipeline (bounded thread pool)
            |
            v
   per-file cleaner (engine)  -->  outcome + before/after snapshots
            |
            v
     event channel  -->  GPUI entity update  -->  render
```

`metaclean-core` has no dependency on GPUI. It owns every rule about which files are supported, how metadata is removed, how outcomes are classified, and how work is parallelized. `metaclean-app` owns presentation state only: it calls into the core, receives outcomes, and renders them.

## Design decisions

### Native engine first

The app performs cleaning with pure Rust code paths: byte-level container walkers for JPEG, PNG, WebP, GIF, BMP, and SVG; ISO BMFF box and HEIF item table rewriting for HEIC/HEIF/AVIF/MP4/MOV/M4A/M4V/3GP; endian-aware IFD rebuilding for TIFF; and a document rewrite for PDF. This keeps startup fast, avoids spawning external processes, and allows the entire application to ship as one binary. Formats without a native cleaner (RAW, AVI, WMV, and so on) are refused with `FailureKind::Refused` and the original file is left untouched.

### Copy mode is the default

Cleaning writes to a separate output path, reopens the output to verify it parses, and only then publishes it. A failure is terminal for that file and never blocks the rest of the batch. The original source file is preserved on any error.

### Concurrency

`pipeline.rs` runs a fixed number of worker threads over an index-shared work queue. Each worker takes the next unclaimed index, processes the file, emits an event, and continues. Results are reassembled in input order. The default worker count equals the number of available CPU cores, and the settings drawer exposes both presets and a custom count. Because each worker owns its file completely, there is no lock contention on the hot path; the only shared lock is the final result vector, touched once per file. Multiple dropped batches each run their own pipeline in parallel and are drained together on every tick.

### UI

The interface is built directly from GPUI elements in `metaclean-app`. All colors, spacing, radii, and typography come from `theme.rs`. Views never hardcode color values; they call accessor methods on a `Theme` value that is resolved from the current appearance mode and accent color. The dark and light palettes derive surfaces, borders, pills, and muted text from a neutral base mixed with the active accent, so changing the accent or typing a valid hex code recolors the whole window live. The settings drawer is anchored to the right edge and slides in with `ease_out_quint`. Translating a view means calling `i18n::tr` with a key from the embedded locale files.

### Assets

Everything the interface needs at runtime is embedded with `include_bytes!` or `include_str!`. There is no runtime file lookup for fonts, icons, or translations, so the binary is identical in layout on every operating system. The brand mark uses the two baked-color broom SVGs in `assets/brand/` (light and dark variants) rendered through `components/brand_mark.rs`. The application icon lives in `assets/icons/` as a 1024px PNG for Linux window icons and a multi-size ICO embedded as resource ID 1 on Windows by `build.rs` and `metaclean.rc`. Interface strings use ASCII hyphens instead of em dashes.

## Extending the project

### Adding a supported file format

1. Add the extension to the appropriate slice in `crates/metaclean-core/src/file_types.rs`.
2. Add a static test asserting the extension resolves to the expected `FileCategory`.
3. If the format needs a native cleaner, add a module under `crates/metaclean-core/src/engine/` that implements the cleaner function and register it in the engine dispatch.
4. Add an end-to-end test next to the engine module that cleans a real fixture and asserts the removed fields.

### Adding a UI string

1. Add the key and English value to `crates/metaclean-core/assets/locales/en.json`.
2. Add the same key to every other locale file. Temporary English fallback is supported by the lookup, but complete translations are preferred.
3. Reference the key from the view with `i18n::tr`.

### Adding a setting

1. Add the field to `Settings` in `settings.rs` with a serde default.
2. Update the defaults and validation tests.
3. Add the toggle in `components/settings_drawer.rs`.
4. Thread the field into `CleanRequest` in `outcome.rs` and use it in the engine.

## Testing

- Unit tests live next to the code they test in `#[cfg(test)]` modules.
- End-to-end tests live in `crates/metaclean-core/tests/` and exercise the public API with deterministic fixtures and randomized inputs.
- `make test` runs everything. A randomized test must assert an invariant, not a single fixed output.

## Build modes

Debug builds log diagnostics; release builds do not. The switch is `cfg!(debug_assertions)` and is read at compile time.

## Secrets

No secret is ever stored in the repository. Local overrides go into `.env`, which is ignored by git, and `.env.example` documents the available variables.
