import type { PlacementKind } from '../types';
import type { Tool, ToolGeometry } from '../tools/Tool';

/**
 * Geometric type for each built-in tool.
 *
 * The floating panel reads this map (then `tool.geometry`, then placement
 * kind). It does not hard-code wall / door / slab in a component.
 * Legacy `apex.fence` stays loadable and is omitted from the panel.
 * DXF is a File command, not a tool, so it is not listed.
 */
export const TOOL_GEOMETRY_BY_ID: Readonly<Record<string, ToolGeometry>> = {
  select: 'select',
  'place:apex.wall': 'linear',
  'place:apex.beam': 'linear',
  'place:apex.stair': 'linear',
  'place:apex.pipe': 'linear',
  'place:apex.duct': 'linear',
  'place:apex.cable_tray': 'linear',
  'place:apex.site_line': 'linear',
  'place:apex.column': 'point',
  'place:apex.door': 'point',
  'place:apex.window': 'point',
  'place:apex.gate': 'point',
  'place:apex.bench': 'point',
  'place:apex.tree': 'point',
  'place:apex.light': 'point',
  'place:apex.slab': 'area',
  'place:apex.roof': 'area',
  'place:apex.slab_opening': 'area',
  space: 'area',
  'detect-rooms': 'area',
  'place:apex.site_surface': 'area',
  'place:apex.terrain': 'area',
  level: 'grids',
  'ref-point': 'grids',
  'ref-plane': 'grids',
  'construction-line': 'grids',
  'grid-axis': 'grids',
  'section-cut': 'grids',
  'apex.dimension': 'annotation',
  'apex.text_note': 'annotation',
  'apex.move': 'modify',
  'apex.copy': 'modify',
  'apex.parent': 'modify',
  'apex.detach': 'modify',
  'apex.booleanTool': 'modify',
};

/** Same classification keyed by component id, for category tools whose command id is `place:<id>`. */
export const TOOL_GEOMETRY_BY_COMPONENT: Readonly<Record<string, ToolGeometry>> = {
  'apex.wall': 'linear',
  'apex.beam': 'linear',
  'apex.stair': 'linear',
  'apex.pipe': 'linear',
  'apex.duct': 'linear',
  'apex.cable_tray': 'linear',
  'apex.site_line': 'linear',
  'apex.column': 'point',
  'apex.door': 'point',
  'apex.window': 'point',
  'apex.gate': 'point',
  'apex.bench': 'point',
  'apex.tree': 'point',
  'apex.light': 'point',
  'apex.slab': 'area',
  'apex.roof': 'area',
  'apex.roof.pitched': 'area',
  'apex.slab_opening': 'area',
  'apex.site_surface': 'area',
  'apex.terrain': 'area',
};

/** Registered so documents still load, but not offered on the panel. */
const HIDDEN_TOOL_IDS = new Set(['place:apex.fence']);

function geometryFromPlacement(kind: PlacementKind): ToolGeometry {
  switch (kind) {
    case 'point':
      return 'point';
    case 'two_point':
    case 'three_point_arc':
    case 'polyline':
    case 'path':
      return 'linear';
    case 'free':
      return 'area';
    default: {
      const _never: never = kind;
      return _never;
    }
  }
}

/**
 * Panel type for a tool, or null when the tool stays off the panel
 * (hidden alias, legacy fence).
 */
export function resolveToolGeometry(tool: Tool): ToolGeometry | null {
  if (tool.hideFromRibbon) return null;
  if (HIDDEN_TOOL_IDS.has(tool.id)) return null;
  if (tool.geometry) return tool.geometry;
  const byId = TOOL_GEOMETRY_BY_ID[tool.id];
  if (byId) return byId;
  if (tool.componentId) {
    const byComponent = TOOL_GEOMETRY_BY_COMPONENT[tool.componentId];
    if (byComponent) return byComponent;
  }
  if (tool.group === 'select') return 'select';
  if (tool.group === 'transform') return 'modify';
  const kind = tool.placementKind?.();
  if (kind) return geometryFromPlacement(kind);
  if ((tool.group ?? 'create') === 'create') return 'area';
  return null;
}
