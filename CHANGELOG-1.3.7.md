## Virtual Moniknator 1.3.7

### English
- Full GPU dashboard: dedicated VRAM replaces GPU clock in the fourth large square. Shows used/total in GiB, e.g. `7.2/16`; clock is a smaller secondary field when space permits.
- Actual read-only NVIDIA NVML device framebuffer memory. On missing/invalid/unsupported readings, display `N/A` rather than guessing or using system RAM.
- Existing per-card explicit field choices, layout, fonts, presets, startup, settings and optional single-owner CPU hardware provider remain unchanged. No extra privileged sensor reader.
- Includes demo renderer screenshots; they contain synthetic values, not personal telemetry.

### Русский
- Полная карточка GPU: в четвёртом крупном квадрате вместо частоты показывается выделенная VRAM — занято/всего в GiB, например `7.2/16`. Частота остаётся мелким дополнительным полем, если хватает места.
- Реальное чтение видеопамяти NVIDIA NVML без записи. При отсутствии, неподдерживаемом адаптере или ошибке — `N/A`, а не выдуманные цифры или ОЗУ.
- Явные пользовательские настройки полей, расположение, шрифты, пресеты, автозапуск, конфигурация и единственный дополнительный CPU-провайдер сохранены. Второй привилегированный датчик не создаётся.
- В приложенных превью только демонстрационные показатели, без персональной телеметрии.
