export const WIDGETS = [
  { id: "delta", name: "Delta" },
  { id: "relative", name: "Relative" },
  { id: "tyres", name: "Tyres" },
  { id: "gear", name: "Gear / RPM" },
  { id: "inputs", name: "Inputs" },
  { id: "fuel", name: "Fuel" },
  { id: "session", name: "Flags / Time" },
  { id: "radar", name: "Radar" },
  { id: "standings", name: "Standings" },
  { id: "strategy", name: "Strategy" },
  { id: "track", name: "Track position" },
  { id: "map", name: "Track map" },
] as const;

export type WidgetId = (typeof WIDGETS)[number]["id"];
export interface Placement { x: number; y: number; visible: boolean }
type Layout = Record<WidgetId, Placement>;

export const profiles = ["Default", "Practice", "Qualifying", "Race", "Endurance"] as const;
export type Profile = typeof profiles[number];
export const settings = $state({
  profile: "Default" as Profile, auto: false, scale: 1, opacity: 82, range: 15,
  classOnly: false, reserve: 1, voice: false, error: ""
});
const settingsKey = "teremety.settings.v2";
try {
  const s = JSON.parse(localStorage.getItem(settingsKey) ?? "{}");
  if (profiles.includes(s.profile)) settings.profile = s.profile;
  for (const key of ["auto", "classOnly", "voice"] as const) settings[key] = s[key] === true;
  if (s.scale >= 0.6 && s.scale <= 1.5) settings.scale = Number(s.scale);
  if (s.opacity >= 20 && s.opacity <= 100) settings.opacity = Number(s.opacity);
  if ([10,15,25,50].includes(s.range)) settings.range = s.range;
  if ([0,0.5,1,2].includes(s.reserve)) settings.reserve = s.reserve;
} catch {
  settings.error = "Settings unavailable";
}

function layoutKey() {
  return settings.profile === "Default" ? "teremety.layout.v1" : "teremety.layout.v2." + settings.profile;
}

export function sessionProfile(session: number): Profile {
  if (session >= 10 && session <= 13) return "Race";
  if (session >= 5 && session <= 8) return "Qualifying";
  return "Practice";
}

export function selectProfile(profile: Profile) {
  if (profile === settings.profile) return;
  settings.profile = profile;
  Object.assign(layout, load());
  save();
}

// Edges of the screen, leaving the road clear.
function defaults(): Layout {
  const w = window.innerWidth, h = window.innerHeight;
  const at = (x: number, y: number) => ({ x: Math.round(x), y: Math.round(y), visible: true });
  const racing = settings.profile === "Race" || settings.profile === "Endurance";
  const result = {
    delta: at(w / 2 - 130, 40),
    relative: at(24, 80),
    fuel: at(w - 244, 80),
    tyres: at(24, h - 210),
    gear: at(w / 2 - 140, h - 170),
    inputs: at(w - 224, h - 200),
    session: at(w / 2 - 132, 102),
    radar: at(w / 2 - 90, h - 380),
    standings: at(24, 300),
    strategy: at(w - 244, 236),
    track: at(w / 2 - 154, 170),
    map: at(w - 540, 60),
  };
  result.standings.visible = racing;
  result.strategy.visible = racing;
  result.track.visible = settings.profile === "Endurance";
  result.map.visible = racing;
  result.radar.visible = settings.profile !== "Qualifying";
  if (settings.profile === "Qualifying") result.relative.visible = false;
  return result;
}

function load(): Layout {
  const layout = defaults();
  try {
    const saved = JSON.parse(localStorage.getItem(layoutKey()) ?? "{}");
    for (const { id } of WIDGETS) {
      const s = saved[id];
      if (s && Number.isFinite(s.x) && Number.isFinite(s.y)) {
        layout[id] = { x: s.x, y: s.y, visible: s.visible !== false };
      }
    }
  } catch {
    // Unreadable or blocked storage: use defaults.
  }
  return layout;
}

export const layout = $state<Layout>(load());

export function save() {
  try {
    settings.error = "";
    localStorage.setItem(layoutKey(), JSON.stringify(layout));
    localStorage.setItem(settingsKey, JSON.stringify(settings));
  } catch {
    settings.error = "Settings could not be saved";
  }
}

export function reset() {
  Object.assign(layout, defaults());
  save();
}
