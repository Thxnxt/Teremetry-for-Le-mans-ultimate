# Tyres · v0.5.0-dev M4

## Quick test

1. Enable Demo Mode and open Tyres. This page uses a seeded Monza history, separate from the animated HUD and the four-lap Replay fixture.
2. Select Stint 1 for the hot front-left outer shoulder. Switch between Show wear and Show life. Compare the Medium and Soft rows.
3. Select Latest stint, 70 L and 10 laps. With factory pit settings, Simul. should favour changing all four tyres and Seq. should favour keeping the set. Service rule and fill here are local scenario overrides.
4. Enable Use measured tyre deg in Strategy. Three clean laps with valid corrected pace and a defined slope are required. M2 floors negative slopes at zero. Using your own slope to model a rival remains an assumption.
5. Play Monza demo in Replay, wait for the lap count and open Tyres. The whole file is analysed independently of the playhead. Older recordings can lack compound, inner layer, carcass or target. Expect N/A, Assumed default and insufficient evidence for advice. Exit Replay to restore the original history.

## Model and validation

- Keep Tyre & Brake Temps enabled when collecting live history. The launcher continues sampling scoring at about 2 Hz when the HUD is hidden. Missing telemetry and short cautions can still cause gaps. Start recording before pit entry for offline checks.
- A pit visit with a rise of at least 2 percentage points on one wheel or a changed compound index/name starts a tyre stint. A partial replacement currently starts a new history for all wheels. Refuelling alone keeps the same history. Age starts at first observation or pit exit and includes non-clean laps. Joining mid-stint underestimates age.
- Wear assumes 1.0 means new. Zero is unavailable. Linear life projections use clean lap mean loss in percentage points. Thermal summaries include non-pit samples, including caution laps. See the Spa validation below for the confirmed units and the remaining checks. The ±5 °C target band and the outer shoulder alert above an 8 °C difference are heuristics.
- Corrected seconds = lap seconds + (first observed stint litres − lap start litres) × 0.75 kg/L × 0.032 s/kg. The slope is a least-squares fit against lap number. Track evolution, traffic and driving errors can also affect it.
- Estimated gain = positive slope × observed tyre age in laps × next laps − warmup. Subtract the extra stationary time for four tyres over fuel only. Positive favours changing. A projected cliff within the horizon or puncture overrides the time comparison when sufficient data exists.
- Validate the same run live and via .trm, including a fuel-only stop, a tyre change, a caution and an invalid lap. Check launcher/HUD handoff, long sessions, Windows MSVC and game performance before release.

## Live LMU validation · Spa GT3, v0.5.0-beta.2

- Higher raw wear and `lifePct` values mean more tyre life remaining for the GT3 tested. Values fell on all four tyres during the run.
- Raw `optimal_temp` was 92°C on all four tyres. Raw surface temperatures were approximately 321–332 K in the same shared-memory check.
- Live Virtual Energy (VE) readings showed average consumption of 4.77 percentage points per lap across two clean laps.
- Still to verify in LMU are actual yellow conditions (`underYellow=1` / FCY) and the displayed left/right IMO labels against the in-game tyre display.
