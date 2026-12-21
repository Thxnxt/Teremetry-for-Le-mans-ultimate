# Teremety

Live HUD overlay for Le Mans Ultimate: Tauri 2 + Rust + Svelte.

## 0.4.0 launcher

Open **Overlays** to configure the six main panels. **Show HUD** or closing
the launcher sends it to the tray. Use **Open Teremety** there to return.
**Layouts** also controls the map, radar and other optional widgets.
Use **Settings** for lap comparisons, CSV, Thai spotter, automatic updates,
fuel reserve and service estimates. **Diagnostics** reports the live link.

Set the pit marker in metres from the start of a lap while connected.
The countdown targets this user-defined marker. Set planned litres, L/s
and tyre duration for the sequential service estimate. The demo marker is
illustrative. Wear assumes the reported fraction is remaining tyre life.
Test the web preview with `npm run dev` and the Windows app with
`npm run tauri dev`. The signed GitHub build enables update installation.

## Set up (Windows 10/11, once)

1. Install [Rust](https://rustup.rs) (MSVC toolchain), [Node.js 22+](https://nodejs.org)
   and the Visual Studio Build Tools with "Desktop development with C++".
2. WebView2 is usually present. If the app will not start, install the WebView2 Runtime.
3. In LMU: enable **Enable Plugins** in Settings > Gameplay, restart the game,
   and use **Borderless** window mode. No plugin DLL is needed.

## Phase 0: verify the memory layout first

Get in a car on track, then:

    cargo run -p lmu-telemetry --bin lmu-diag

You want `RESULT : PASS`. Then compare RPM, speed, gear, fuel, tyre pressures and
brake temperatures with the in-game screens. PASS means the values are plausible,
not that every field is right.

| Option | Use |
| --- | --- |
| `--watch` | Repeat twice a second (second monitor) |
| `--dump snap.bin` | Save a snapshot. It holds names, Steam IDs, server IP and paths: keep it private |
| `--file snap.bin` | Decode a saved snapshot |
| `--mock` | Run the checks on demo data |

## Run

    npm install
    npm run tauri dev      # development
    npm run tauri build    # installer in target/release/bundle/nsis/

| Control | Action |
| --- | --- |
| Ctrl+Shift+E | Edit mode (click-through off): drag, hide and show widgets |
| Ctrl+Shift+H | Hide or show the overlay |
| Tray icon | Edit mode, demo data, reset layout, quit |

Demo Mode uses synthetic Monza data with a known consumption rate.
Live estimates require a complete clean lap after the initial partial lap.

Without the game, you can also test the real shared-memory path:
`cargo run -p lmu-telemetry --example fake_lmu` (close LMU first).

## Publish Windows updates

Branch builds attach an installer to the Actions run. Stable version tags such
as `v0.1.0` build a signed NSIS installer and attach it with `latest.json` to a
draft GitHub Release. Publish the draft after testing the installer.

For preview builds use `npm version 0.5.0-beta.1 --no-git-tag-version --ignore-scripts`
then `node tools/sync-version.mjs` before reviewing the diff. Preview tags
(alpha, beta or rc with a numeric suffix) produce draft pre-releases without
latest.json. The public key can also be supplied as a secret, which takes priority.

1. Use a repository with public release downloads. The updater reads
   `releases/latest/download/latest.json` from the repository that built it.
2. Generate a signing key outside the checkout with
   `npm run tauri signer generate -- -w ../teremety-updater.key`. Back up the
   private key securely. Set the repository variable `TAURI_UPDATER_PUBLIC_KEY`
   to the contents of the `.pub` file. Set the repository secrets
   `TAURI_SIGNING_PRIVATE_KEY` to the private key contents and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` to its password.
3. From a clean main branch run `npm version patch` to increment the version
   across npm, Rust and Tauri, commit it and create the version tag.
   Run `git push --atomic origin main --follow-tags` to start the release build.
4. Install the first GitHub Release build once. It checks for updates when
   launched. Open **App updates** from the tray (or enter edit mode) and select
   **Install update & restart** when an update is available. The app verifies
   the installer signature before starting the upgrade.
   Enable **Auto-install at startup** to install and restart automatically.
   Teremety checks for the LMU shared memory mapping before download and
   again before the automatic restart. Manual installation remains available.

Test two consecutive releases on Windows before distribution. Install the
older build, move a widget, publish the newer build, then verify the version
and widget position after updating and restarting. Regular branch builds
have no update endpoint.

## How crashes and bad data are prevented

| Risk | Guard |
| --- | --- |
| Layout drift in Rust | Compile-time size and `offset_of!` assertions for every field |
| Unaligned or dangling reads | Copy to an owned buffer, then `read_unaligned` with bounds checks |
| Invalid bit patterns | No `bool` or enums in the raw structs |
| Mapping too small | `VirtualQuery` region check (page-rounded, so it catches only large differences) |
| Torn reads | Two copies must match |
| Changed game layout | Value checks every frame (ranges, unit orientation vectors, scoring/telemetry agree). HUD is hidden on failure |
| Missing fields | Capability probe; widgets collapse (3 zones > 1 temperature > nothing) |

Limits:

- `LMU_Data` has **no layout version and no update counters** (`mVersionUpdateBegin/End`
  belong to the older rF2 plugin). `gameVersion` is shown when available.
- The layout comes from the community mirror
  [TinyPedal/pyLMUSharedMemory](https://github.com/TinyPedal/pyLMUSharedMemory) (MIT),
  not from the official header. `tools/verify_header.cpp` compares it with yours.
- The game's own shared-memory lock is not used yet.

After a game update that changes the layout: update the mirror, run
`python tools/gen_layout.py <folder containing pyLMUSharedMemory>`, rebuild,
and run `lmu-diag` again. (On PowerShell the command is `python`, the same.)

Log file: `%LOCALAPPDATA%\Teremety\logs\teremety.log`

## Assumptions to confirm in game

- Tyre wear: 1.0 means new.
- Tyre zones are left/centre/right across the car, not inner/outer.
- Relative gaps are estimates from each car's time into its lap (scoring, about 5 Hz).
- Delta is the game's own `mDeltaBest`.
- Tyre colour thresholds (70-100 °C) are generic.

## Troubleshooting

- **Nothing over the game:** use Borderless, not exclusive fullscreen. Primary monitor only for now.
- **Hotkey ignored:** another program owns it, or LMU runs as administrator. Use the tray.
- **"Not found":** Enable Plugins is off, or the game was not restarted.

## 0.3.0 driving test

Race and Endurance enable Track map. The route builds from observed X/Z
positions as cars drive. Unobserved sections stay open. White marks your
car, blue marks your class and amber marks other classes.

Use Compare laps in edit mode to freeze a snapshot, then select two laps.
Move the distance slider to compare speed, throttle and brake at the same
track position. Brake markers show the first sample at 20% after release
below 5%. Partial traces can be compared but only continuous full laps
with reported times show a time difference. Refresh takes another snapshot.
For a quick test use Demo data for just over two minutes.

Open edit mode with Ctrl+Shift+E. Select Race for standings, flags, radar
and strategy, or Endurance to also show the linear lap position strip.
Use Move menu to reach covered widgets. Default keeps the old layout.
Auto profile selects Practice, Qualifying or Race from the live session.
Scale, opacity, range, class filter and fuel reserve are shared settings.

Radar uses scoring positions and hides when clear. The optional Thai
spotter needs a Thai speech voice in WebView2. Check left and right with
a second car in practice. Verify flag timing and class positions in game.
The strategy estimate uses your pace, the session limits and a reserve.
Fuel stops assume full tanks. Cautions, race leader pace and mandatory
stops can change the finish estimate. Stint range uses the lower of
available fuel and virtual energy ranges.

Export CSV saves the latest 18,000 scoring samples to Documents/Teremety.
The memory buffer resets on track, player, session, demo mode or clock
reset and closes with the app. Export before switching. The demo uses
40-second laps. Allow 80 seconds for one complete measured lap.
