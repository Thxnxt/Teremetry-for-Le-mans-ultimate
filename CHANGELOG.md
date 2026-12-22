# Teremety

## 0.5.0-beta.2

- Use the player yellow indicator and full-course phase for cautions. Record raw scoring flags in new sessions for verification.
- Separate HUD and launcher input event names. Add Ctrl+Shift+T for the launcher and Ctrl+Shift+R for session recording.
- Distinguish qualifying improvements, garage resets and race overtakes. Review beta.1 markers in memory without changing saved flags.
- Label practice, qualifying and warmup separately from race planning.
- Detect the garage stall transition after pit entry. Show separate Pit In and Garage Return markers in existing Beta 2 recordings without rewriting the files.

## 0.5.0-beta.1

- Added 30/60 Hz Canvas inputs, local Inter, performance reports, Live Delta and lap comparison.
- Added fuel and pit strategy, undercut forecasts, .trm replay, tyre wear and stint analysis.
- Count observed tyre age including non-clean laps and follow hidden HUD pit visits through launcher scoring.
- Show shortcut and duplicate-instance warnings, log state transitions and format integer metrics without trailing decimals.
- [Beta installation, privacy and validation notes](RELEASE_NOTES_v0.5.0-beta.1.md)

## 0.4.1

- Added a horizontal inputs panel with a rotating steering wheel, live pedal traces, ABS and TC indicators, clutch, brake and throttle percentages, gear and speed.

## 0.4.0

- Added a desktop launcher with overlay previews, layout profiles, settings, LMU_Data diagnostics and a signed update prompt.
- Added six configurable HUD panels for inputs, fuel, standings, relative positions, tyre and brake temperatures and pit estimates. Each panel saves scale, opacity, theme and placement per profile.
- Added a Monza driving simulation and a browser preview with an explicit desktop-only updater message.
- Added a per-track pit braking marker and configurable sequential service estimates.
- Kept lap comparison, CSV export, circuit mapping and additional race widgets available through Settings and Layouts.
- Added Windows cargo check and a release signing preflight. Stable updates become available after the GitHub draft is published.
