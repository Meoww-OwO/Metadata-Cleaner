# Metaclean

Metaclean is a desktop application that removes metadata from images, media files, and PDF documents. It is written in Rust and renders its interface with GPUI, ships as one self-contained binary per platform, and embeds its interface assets, icons, fonts, and translations inside that binary.

The application is inspired by the workflow of ExifCleaner, but it is an independent implementation: the processing engine is native Rust, the interface is a GPUI view tree, and the layout is a fresh design that follows the same task flow.

## Features

- Batch cleaning of images, media files, and PDF documents.
- Drag and drop for files and folders (multiple drops queue as parallel batches), with recursive folder scanning.
- Bounded-concurrency worker pool that saturates available CPU cores, with a custom thread count option.
- Copy mode (originals stay untouched) and overwrite mode.
- Optional preservation of orientation, color profile, resolution, and timestamps.
- Before/after metadata inspection for every processed file.
- Light, dark, and system appearance with a custom accent color; the palette follows the accent, the hex input updates it live, and the settings drawer slides in from the right.
- 26 interface languages, switchable without restarting.
- No network access, no telemetry.

## Supported formats

Native cleaning is implemented in Rust for:

- Images: jpg, jpeg, png, webp, gif, heic, heif, avif, tiff, tif, bmp, svg.
- Media: mp4, mov, m4a, m4v, 3gp.
- Documents: pdf.

For BMP, trailing data after the pixel array is removed. For SVG, comments, XML metadata, title, and description nodes are stripped. For TIFF, IFD entries are rebuilt endian-aware with orientation, color profile, and resolution preservation.

Files with other extensions (raw formats, avi, wmv, and so on) are refused with an explicit "unsupported" outcome and are left untouched. No external tools are bundled or invoked.

## Requirements

- Rust 1.100 or newer with Cargo.
- GNU Make (optional, the Makefile wraps common Cargo commands).
- Linux only: development packages required by GPUI (Wayland/X11, Vulkan, fontconfig). See the GPUI platform documentation for the distribution specific package list.

## Build and run

```sh
make build
cargo run --release -p metaclean-app
```

The release binary is produced at `target/release/metaclean` (`metaclean.exe` on Windows).

## Release packages

Pushing a `v*` tag runs `.github/workflows/release.yml`. It builds and publishes:

- Windows: `Metaclean-<version>-windows-x64-setup.exe` and `-portable.zip`, plus the same pair for `x86` and `arm64` (all Windows ABI targets).
- Linux: `metaclean-<version>_amd64.deb`, `metaclean-<version>-1.x86_64.rpm`, and `Metaclean-<version>-x86_64.AppImage`.
- macOS: `Metaclean-<version>-macos-x64.dmg` and `Metaclean-<version>-macos-arm64.dmg`.

The packaging scripts also run locally:

```sh
# Windows (PowerShell): builds the target, then the portable zip and Inno Setup installer
./packaging/windows/package.ps1 -Version 0.1.0 -Target x86_64-pc-windows-msvc -Arch x64
# Linux
VERSION=0.1.0 bash packaging/linux/package.sh
# macOS
VERSION=0.1.0 bash packaging/macos/package_macos.sh aarch64 aarch64-apple-darwin
```

The Windows binary is built with the Windows GUI subsystem so no console window opens on launch. Release binaries are unsigned.

## Make targets

- `make clean`: remove every build artifact.
- `make build`: build the workspace in debug mode.
- `make build-release`: build the optimized single-binary release.
- `make test`: run the full test suite.
- `make clippy`: lint with warnings denied.
- `make check`: lint and test.

## Configuration

Settings are stored as JSON in the platform configuration directory:

- Windows: `%APPDATA%\metaclean\settings.json`
- macOS: `~/Library/Application Support/metaclean/settings.json`
- Linux: `$XDG_CONFIG_HOME/metaclean/settings.json` or `~/.config/metaclean/settings.json`

Copy `.env.example` to `.env` to override the configuration directory with `METACLEAN_CONFIG_DIR`.

## Tests

```sh
make test
```

The suite covers per-function unit tests and end-to-end tests for the cleaning pipeline, including randomized scenarios.

## Documentation

Architecture, design decisions, and extension guides live in [DEVELOPMENT.md](DEVELOPMENT.md).

## License

MIT. The bundled translations originate from the MIT-licensed ExifCleaner project and remain under the same license.
