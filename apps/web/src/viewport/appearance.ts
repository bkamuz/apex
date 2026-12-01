import type { ElementListDto } from '../types';

/** RGB albedo for the lit 3D fill. Plan poche and CAD edges stay neutral. */
export type Rgb = readonly [number, number, number];

/** Unassigned meshes keep the historical neutral fill. */
export const DEFAULT_ALBEDO: Rgb = [0.72, 0.76, 0.8];

const PLASTER: Rgb = [0.93, 0.91, 0.87];
const CONCRETE: Rgb = [0.76, 0.75, 0.72];
const GREEN_ROOF: Rgb = [0.36, 0.5, 0.3];
const DARK_ACCENT: Rgb = [0.26, 0.22, 0.18];
const WOOD: Rgb = [0.52, 0.36, 0.22];
const FRAME: Rgb = [0.15, 0.16, 0.17];
const METAL: Rgb = [0.22, 0.24, 0.26];
const FENCE: Rgb = [0.33, 0.36, 0.32];
const SOIL: Rgb = [0.64, 0.5, 0.34];
const STONE: Rgb = [0.72, 0.67, 0.58];

const BENCH_STEEL: Rgb = [0.28, 0.3, 0.33];
const BENCH_WOOD: Rgb = [0.55, 0.38, 0.22];
const BARK: Rgb = [0.36, 0.26, 0.16];
const FOLIAGE: Rgb = [0.24, 0.48, 0.2];
const POLE_METAL: Rgb = [0.16, 0.17, 0.19];
const LAMP: Rgb = [1, 0.93, 0.72];

const BY_COMPONENT: Record<string, Rgb> = {
  'apex.wall': PLASTER,
  'apex.slab': CONCRETE,
  'apex.roof': GREEN_ROOF,
  'apex.pitched_roof': GREEN_ROOF,
  'apex.roof.pitched': GREEN_ROOF,
  'apex.column': DARK_ACCENT,
  'apex.beam': DARK_ACCENT,
  'apex.stair': STONE,
  'apex.door': WOOD,
  'apex.window': FRAME,
  'apex.gate': METAL,
  'apex.fence': FENCE,
  'apex.site_line': FENCE,
  'apex.terrain': SOIL,
  'apex.bench': BENCH_STEEL,
  'apex.tree': BARK,
  'apex.light': POLE_METAL,
};

/** Second albedo (normal length 5) and lamp head (normal length 4). */
const ACCENT: Record<string, Rgb> = {
  'apex.bench': BENCH_WOOD,
  'apex.tree': FOLIAGE,
};

const EMISSIVE: Record<string, Rgb> = {
  'apex.light': LAMP,
};

const SURFACE: Record<string, Rgb> = {
  lawn: [0.4, 0.64, 0.26],
  path: [0.62, 0.48, 0.32],
  gravel: [0.64, 0.62, 0.56],
  paved: [0.82, 0.8, 0.74],
  driveway: [0.22, 0.23, 0.25],
};

const BY_CATEGORY: Record<string, Rgb> = {
  wall: PLASTER,
  slab: CONCRETE,
  roof: GREEN_ROOF,
  column: DARK_ACCENT,
  beam: DARK_ACCENT,
  stair: STONE,
  site: SURFACE.paved,
  topo: SOIL,
  fence: FENCE,
  site_line: FENCE,
};

/** Per-element fill colour. Site surfaces follow `surface_kind`; glass is tinted in the shader. */
export function appearanceRgb(el: {
  component_id: string;
  category: string;
  surface_kind?: string | null;
}): Rgb {
  if (el.component_id === 'apex.site_surface') {
    const kind = el.surface_kind ?? '';
    return SURFACE[kind] ?? SURFACE.lawn;
  }
  return BY_COMPONENT[el.component_id] ?? BY_CATEGORY[el.category] ?? DEFAULT_ALBEDO;
}

export function appearanceByPick(elements: readonly ElementListDto[]): Map<number, Rgb> {
  const map = new Map<number, Rgb>();
  for (const el of elements) map.set(el.pick_id, appearanceRgb(el));
  return map;
}

/** Primary, wood/foliage, and lamp-head colours for one scene upload. */
export function appearanceChannels(elements: readonly ElementListDto[]): {
  appearanceByPick: Map<number, Rgb>;
  accentByPick: Map<number, Rgb>;
  emissiveByPick: Map<number, Rgb>;
} {
  const appearanceByPick = new Map<number, Rgb>();
  const accentByPick = new Map<number, Rgb>();
  const emissiveByPick = new Map<number, Rgb>();
  for (const el of elements) {
    const primary = appearanceRgb(el);
    appearanceByPick.set(el.pick_id, primary);
    const accent = ACCENT[el.component_id];
    if (accent) accentByPick.set(el.pick_id, accent);
    const emissive = EMISSIVE[el.component_id];
    if (emissive) emissiveByPick.set(el.pick_id, emissive);
  }
  return { appearanceByPick, accentByPick, emissiveByPick };
}

/**
 * How far a plan slab fill moves from the neutral paper colour toward the
 * material. Floors stay paper (0) so the drawing stays a line drawing;
 * site surfaces and terrain wash in so the yard reads.
 */
function isYardElement(el: { component_id: string; category?: string }): boolean {
  return (
    el.category === 'site' ||
    el.category === 'topo' ||
    el.component_id === 'apex.site_surface' ||
    el.component_id === 'apex.terrain'
  );
}

export function planWashByPick(elements: readonly ElementListDto[]): Map<number, number> {
  const map = new Map<number, number>();
  for (const el of elements) {
    if (isYardElement(el)) map.set(el.pick_id, 0.85);
  }
  return map;
}

/**
 * Plan draw order for the yard. 1 = terrain, drawn first. 2 = a site
 * covering (lawn, path, paving, …), drawn after so it wins a depth tie
 * and stays above the terrain. Everything else stays 0.
 */
export function planOrderByPick(elements: readonly ElementListDto[]): Map<number, number> {
  const map = new Map<number, number>();
  for (const el of elements) {
    if (el.category === 'topo' || el.component_id === 'apex.terrain') map.set(el.pick_id, 1);
    else if (el.category === 'site' || el.component_id === 'apex.site_surface') map.set(el.pick_id, 2);
  }
  return map;
}
