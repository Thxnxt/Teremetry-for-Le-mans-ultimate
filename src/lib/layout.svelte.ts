export const WIDGETS = [
  { id: "liveDelta", name: "Live Delta" },
  { id: "pit", name: "Pit countdown" },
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
export interface Placement { x: number; y: number; visible: boolean; scale?:number; opacity?:number; theme?:string }
type Layout = Record<WidgetId, Placement>;

export const profiles = ["Default", "Practice", "Qualifying", "Race", "Endurance"] as const;
export type Profile = typeof profiles[number];
export const settings = $state({
  profile: "Default" as Profile, auto: false, scale: 1, opacity: 82, range: 15,
  reference: "Session Best", refresh: 60, classOnly: false, reserve: 1, voice: false, error: ""
});
const settingsKey = "teremety.settings.v2";
try {
  const s = JSON.parse(localStorage.getItem(settingsKey) ?? "{}");
  if (profiles.includes(s.profile)) settings.profile = s.profile;
  for (const key of ["auto", "classOnly", "voice"] as const) settings[key] = s[key] === true;
  if (["Session Best","Personal Best","Demo Best"].includes(s.reference)) settings.reference=s.reference;
  if (s.refresh === 30) settings.refresh = 30;
  if (s.scale >= 0.6 && s.scale <= 1.5) settings.scale = Number(s.scale);
  if (s.opacity >= 20 && s.opacity <= 100) settings.opacity = Number(s.opacity);
  if ([10,15,25,50].includes(s.range)) settings.range = s.range;
  if ([0,0.5,1,1.5,2].includes(s.reserve)) settings.reserve = s.reserve;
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
  const desktop = "__TAURI_INTERNALS__" in window;
  const w = desktop ? screen.width : window.innerWidth;
  const h = desktop ? screen.height : window.innerHeight;
  const fit = Math.min(1, Math.max(.5,(w-64)/1250));
  const at = (x: number, y: number) => ({
    x: Math.round(x), y: Math.round(y), visible: true,
    scale: fit < 1 ? fit : undefined
  });
  const racing = settings.profile === "Race" || settings.profile === "Endurance";
  const result = {
    liveDelta: at(w/2-161*fit, 40+230*fit),
    delta: at(w / 2 - 130, 40),
    pit: at((w-160*fit)/2, 40),
    relative: at(16, h - 215*fit - 60),
    fuel: at(w - 322*fit - 16, 40),
    tyres: at(w - 322*fit - 16, h - 208*fit - 60),
    gear: at(w / 2 - 140, h - 170),
    inputs: at(w/2 - 300*fit, h - 112*fit - 60),
    session: at(w / 2 - 132, 102),
    radar: at(w / 2 - 90, h - 380),
    standings: at(16, 40),
    strategy: at(w - 244, 236),
    track: at(w / 2 - 154, 170),
    map: at(w - 540, 60),
  };
  result.gear.visible = result.delta.visible = result.session.visible = false;
  result.standings.visible = racing || settings.profile === "Default";
  result.strategy.visible = false;
  result.track.visible = settings.profile === "Endurance";
  result.map.visible = racing;
  result.radar.visible = racing;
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
        layout[id] = { x: s.x, y: s.y, visible: s.visible !== false,
          scale: s.scale >= .5 && s.scale <= 1.5 ? Number(s.scale) : undefined,
          opacity: s.opacity >= 0 && s.opacity <= 100 ? Number(s.opacity) : undefined,
          theme: ["Carbon","Ice","Amber"].includes(s.theme) ? s.theme : "Carbon" };
      }
    }
  } catch {
    // Unreadable or blocked storage: use defaults.
  }
  return layout;
}

export const layout = $state<Layout>(load());

window.addEventListener("storage", (event) => {
  if (event.key === settingsKey && event.newValue) {
    Object.assign(settings, JSON.parse(event.newValue));
    Object.assign(layout, load());
  } else if (event.key === layoutKey()) Object.assign(layout, load());
});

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
