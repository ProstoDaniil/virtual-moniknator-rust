# Third-party notices
This is a derivative/local implementation of Moniknator, original source GPL-3.0-only: https://github.com/ProstoDaniil/moniknator
The upstream physical monitor and this release use LibreHardwareMonitor only through the optional single-owner sensor provider. No separate privileged startup task is installed. No assets from commercial anime or game media included. Weather data © Open-Meteo, CC BY 4.0 — https://open-meteo.com/.
Rust dependency terms and license files are in licenses/crates/ and licenses/CRATES.csv. Cargo.lock pins all versions. Microsoft Windows, NVIDIA NVML and Windows PowerShell/curl are system installed and not redistributed.

Virtual Moniknator distinct purple V monitor icon: original project artwork, GPL-3.0-only with this source. No third-party image used.

## Optional hardware sensor provider
LibreHardwareMonitor (MPL-2.0), upstream source at https://github.com/LibreHardwareMonitor/LibreHardwareMonitor and dependency notices under licenses/lhm-dependencies. Exact dependency binaries and upstream corresponding source information as in the verified Moniknator Rust physical sensor bridge. Bridge source is included in sensor-bridge; Microsoft .NET 10 Runtime is an external prerequisite and is not redistributed.