# Virtual Moniknator 1.3.7

A native Rust desktop monitoring widget for Windows x64, with an independent visual editor, animated scenes, customized window silhouettes and reusable widget cards. Separate from [Moniknator Rust for physical USB LCDs](https://github.com/ProstoDaniil/moniknator-rust). This application never connects to COM/USB; optional CPU hardware sensors use an explicitly approved, single-owner provider.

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
- Native read-only Windows metrics, optional NVIDIA NVML; CPU/GPU load and frequency, RAM used/free/utilization and configured data rate (SMBIOS MT/s), disk/network/battery and supported temperature readings. Windows-style PDH CPU load/frequency estimate is distinct from hardware sensors. Missing CPU die temperature, package power or fan readings are not fabricated; the optional hardware provider can run independently with explicit Windows UAC, or share the current physical provider without duplicate polling.
- Optional Windows GSMTC media card: locally available title and artist, play/pause, previous/next and source switch when supported. Commands execute only on user clicks; no music download, autoplay or artwork retrieval.
- Weather via [Open-Meteo](https://open-meteo.com/) (CC BY 4.0), configurable city, optional.

## Hardware sensors and typography (1.3.6)

- CPU temperature, package power, sensor clock and fan (when available) work independently with the bundled optional provider. Install [Microsoft .NET 10 Runtime x64](https://dotnet.microsoft.com/download/dotnet/10.0); in the **Widget** tab click **Enable CPU hardware sensors (UAC)** and approve elevation using the same Windows account. Click Stop own CPU hardware provider to stop it. The base app starts without admin or .NET. No automatic elevation, new service, or additional admin startup task.
- When using both apps, enable LHM and local sensor sharing in [Moniknator Rust 2.0.2](https://github.com/ProstoDaniil/moniknator-rust/releases/tag/v2.0.2). A local mutex coordinates a single hardware reader, standalone yields to the physical monitor. Only fresh validated local appdata readings are shared; stale/missing readings disappear. There is no network transfer for hardware sensors.
- **Screen > Font / text sizes**: Segoe UI, Tahoma, Arial, Verdana, Consolas or Georgia, Auto/Normal/Bold weight, independently adjustable title/value/detail, weekday, weather city/condition/wind text scales. Header panel controls clock/date, weather temperature/icon; all text fits within safe margins. Windows fonts are not redistributed. CPU/GPU/RAM cards can show up to four large configurable values.

![Typography and header controls (demo)](docs/ui-smoke-typography.png)

## Full GPU dashboard (1.3.7)

- The four default large values now show GPU load, temperature, power and **VRAM GiB (used/total)**. GPU clock stays in the smaller auxiliary row when space permits. Explicit per-card field selections and existing layouts, themes, fonts and settings remain unchanged.
- VRAM is the NVIDIA NVML device framebuffer measurement (dedicated GPU memory, not system RAM), divided by 2³⁰. Missing/invalid readings show `N/A`; unsupported adapters are not given fabricated usage. The optional CPU hardware provider and shared sensor protocol are unchanged.

![Full GPU dashboard (synthetic demo)](docs/gpu-vram-wide-demo.png)

## Start

Download the portable Windows x64 ZIP, extract into a persistent directory, and run START.cmd. The desktop widget uses independent settings under %APPDATA%/VirtualMoniknatorRust. Open the designer to modify your layout and themes. Optional startup uses only a dedicated current-user HKCU Run value; no new admin task or physical app changes.

No game integrations are included. No USB/COM writes.

## Build and verification

Windows x64, Rust MSVC: cargo build --release --locked; cargo test --release --locked. The 1.3.6 release passed 63 Rust tests and native GUI smoke, card silhouettes, live scene and effect/pause checks. Public build uses remapped local source paths, and its screenshot generator uses only synthetic demo metrics. Original art is procedural; no third-party game/anime imagery.

## License and credits

GPL-3.0-only. See LICENSE, THIRD_PARTY_NOTICES.md and licenses/ for complete dependency terms and source references. Derived from the original [Moniknator project](https://github.com/ProstoDaniil/moniknator) authored by ProstoDaniil; the distinct purple V monitor icon is original artwork.

### Individual fonts (1.3.6)
Click the Aa badge on any card in Pages and widgets. Choose its own font and weight, then adjust the three size controls or leave automatic fit. Reset to global and auto removes local font and size overrides. Click clock/date/weather header itself, then Font; each header keeps independent font/weight. All cards/headers inherit global typography by default. Windows system fonts are not redistributed.

![Individual card font chooser (demo)](docs/ui-smoke-card-local-font.png)

**1.3.7 verification:** 67/67 Rust tests, rustfmt check, Clippy (no errors, existing style warnings), release EXE offscreen demo and N/A preview, valid read-only NVML probe, config migration without writes. See `VERIFICATION.txt`.
