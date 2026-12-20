export const WIDGETS = [
  { id: "delta", name: "Delta" },
  { id: "relative", name: "Relative" },
  { id: "tyres", name: "Tyres" },
  { id: "gear", name: "Gear / RPM" },
  { id: "inputs", name: "Inputs" },
  { id: "fuel", name: "Fuel" },
] as const;

export type WidgetId = (typeof WIDGETS)[number]["id"];
export interface Placement { x: number; y: number; visible: boolean }
type Layout = Record<WidgetId, Placement>;

const KEY = "teremety.layout.v1";

// Edges of the screen, leaving the road clear.
function defaults(): Layout {
  const w = window.innerWidth, h = window.innerHeight;
  const at = (x: number, y: number) => ({ x: Math.round(x), y: Math.round(y), visible: true });
  return {
    delta: at(w / 2 - 130, 40),
    relative: at(24, 80),
    fuel: at(w - 244, 80),
    tyres: at(24, h - 210),
    gear: at(w / 2 - 140, h - 170),
    inputs: at(w - 224, h - 200),
  };
}

function load(): Layout {
  const layout = defaults();
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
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
    localStorage.setItem(KEY, JSON.stringify(layout));
  } catch {
    // The layout still applies for this run.
  }
}

export function reset() {
  Object.assign(layout, defaults());
  save();
}
