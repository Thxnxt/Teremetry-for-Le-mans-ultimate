# Teremety 0.4.1 · Windows checks

## Local dry run

Use Windows x64, Node 22.12+, stable MSVC Rust, Visual Studio C++ Build Tools,
Windows SDK and WebView2. Run from the project root in PowerShell. Stop if a
command exits with an error.

```powershell
npm.cmd ci
npm.cmd run check
npm.cmd run build
Push-Location src-tauri
cargo check --locked
Pop-Location
cargo test --locked -p lmu-telemetry
cargo run --locked -p lmu-telemetry --bin lmu-diag -- --mock
npm.cmd run tauri build -- --no-bundle
git diff --check
git status -sb
git tag --list v0.4.1
git ls-remote --tags origin refs/tags/v0.4.1
```

If actionlint is installed, run `actionlint .github/workflows/release.yml`.
A local build exercises the unsigned configuration. The protected signing
step runs on GitHub. Only use a new tag matching all version files.
Use `git push --dry-run --atomic origin main v0.4.1` after creating the local
tag to check the proposed push. A dry run does not start Actions.

## UI and functional checklist

1. Run `npm.cmd run dev` for browser preview or `npm.cmd run tauri dev`
   for desktop. Start with Default and Demo Mode on.
2. Toggle each card off, open Preview HUD (Show HUD on desktop), verify
   only that panel disappears, return and re-enable. Repeat for Inputs,
   Fuel, Leaderboard, Relative, Tyres and Pit. On desktop return using
   Open Teremety in the tray.
3. Configure Inputs to 115%, opacity 55%, Amber. Confirm immediate card
   changes, open Preview, close it, open the full HUD and confirm matching
   settings. Restart and check persistence. Switch profiles and return.
4. Choose Edit Layout Mode, drag each panel, click Done and verify dragging
   no longer moves it. In LMU borderless mode confirm clicks reach the game.
   Ctrl+Shift+E toggles editing. Ctrl+Shift+H toggles the HUD.
5. Watch Demo Mode for 60 seconds. Verify that the wheel rotates, the six-second graph scrolls and the clutch, brake and throttle bars respond. Check speed, throttle, brake, ABS/TC
   and pit countdown. Look for freezes. Turn off demo and check Diagnostics
   while LMU is closed, then on track. Compare readings with the dashboard.
6. Set the brake marker in Settings, verify distance wraps at the line and
   confirm 30 L at 2.5 L/s plus 24 seconds gives 36 seconds sequentially.
7. Click Check for Updates. Web preview should explain the desktop requirement.
   Signed desktop builds should show availability or current status.
   Test offline retry. On a test PC install an older signed build,
   publish a higher stable version and verify the upgrade and saved layout.

## Release gate

Verify that only v* tags trigger release.yml. Set TAURI_UPDATER_PUBLIC_KEY
in Actions Variables. Supply TAURI_SIGNING_PRIVATE_KEY and
TAURI_SIGNING_PRIVATE_KEY_PASSWORD in Actions Secrets. Keep the original
signing key for upgrades. Verify the draft EXE, signature and Windows
x86_64 entry in latest.json. After publishing as Latest, download the
manifest and installer without authentication and verify the signature.
