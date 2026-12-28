# Virtual Moniknator 1.3.3

A native Rust desktop monitoring widget for Windows x64, with an independent visual editor, animated scenes, customized window silhouettes and reusable widget cards. Separate from [Moniknator Rust for physical USB LCDs](https://github.com/ProstoDaniil/moniknator-rust). This application never connects to COM/USB and installs no privileged sensor driver.

[Русский README](README.ru.md) · [Download Windows x64](https://github.com/ProstoDaniil/virtual-moniknator-rust/releases/latest)

## Screenshots and original artwork

All dashboard values in the gallery are fictional demo samples, not personal telemetry.

| Oval and living lake | Crystal and aurora |
| --- | --- |
| ![Oval widget](docs/oval-lake.png) | ![Crystal widget](docs/crystal-aurora.png) |
| Shield and garden | Hexagon and ocean |
| ![Shield dashboard](docs/shield-garden.png) | ![Hexagonal dashboard](docs/hexagon-ocean.png) |
| Meadow dashboard | Contrast and weekday |
| ![Meadow scene](docs/rounded-meadow.png) | ![Weekday and adaptive text](docs/weekday-contrast.png) |

| Visual designer (demo) | Preset gallery (demo) |
| --- | --- |
| ![Visual editor](docs/ui-smoke-grid.png) | ![Presets](docs/ui-smoke-presets.png) |
| Card shapes | Native window silhouettes |
| ![Card forms](docs/ui-smoke-card-forms-dropdown.png) | ![Window shapes](docs/ui-smoke-shapes-dropdown.png) |

![Original smooth alpine landscape](docs/alpine-art.png)

![Media controls, fictional session](docs/media-controls-demo.png)

## Features

- Sixteen native window silhouettes, shape-aware edge resize, optional aspect lock, always-on-top, system frame toggle, transparency and customizable outlines.
- Visual page/card editor: freely place, swap and resize cards; independent auto/manual text scaling, colors, opacity, outlines and seven card shapes plus legacy style. Per-card outline animation and global pause.
- 39 static backgrounds and custom images, 41 live procedural scenes grouped into landscapes / retro / abstract, independent decorative effects (rain, leaves, sparks, stars, snow, fireflies), adjustable 10/15/30 FPS. Native-resolution rendering, global freeze.
- Adaptive text contrast based on the actual background or independent manual colors. Date, optional weekday, clock 12/24 hours, weather and header styling.
- Native read-only Windows metrics, optional NVIDIA NVML; CPU/GPU load and frequency, RAM used/free/utilization and configured data rate (SMBIOS MT/s), disk/network/battery and supported temperature readings. Windows-style PDH CPU load/frequency estimate is distinct from hardware sensors. Missing CPU die temperature, package power or fan readings are not fabricated; this app does not load the physical monitor's privileged bridge.
- Optional Windows GSMTC media card: locally available title and artist, play/pause, previous/next and source switch when supported. Commands execute only on user clicks; no music download, autoplay or artwork retrieval.
- Weather via [Open-Meteo](https://open-meteo.com/) (CC BY 4.0), configurable city, optional.

## Start

Download the portable Windows x64 ZIP, extract into a persistent directory, and run START.cmd. The desktop widget uses independent settings under %APPDATA%/VirtualMoniknatorRust. Open the designer to modify your layout and themes. Optional startup uses only a dedicated current-user HKCU Run value; no admin task, physical app changes, or privileged driver.

No game integrations are included. No USB/COM writes.

## Build and verification

Windows x64, Rust MSVC: cargo build --release --locked; cargo test --release --locked. 57 Rust tests, native GUI smoke, card silhouettes, live scene and effect/pause checks. Public build uses remapped local source paths, and its screenshot generator uses only synthetic demo metrics. Original art is procedural; no third-party game/anime imagery.

## License and credits

GPL-3.0-only. See LICENSE, THIRD_PARTY_NOTICES.md and licenses/ for complete dependency terms and source references. Derived from the original [Moniknator project](https://github.com/ProstoDaniil/moniknator) authored by ProstoDaniil; the distinct purple V monitor icon is original artwork.
