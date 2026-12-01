import { resolveToolGeometry } from '../../plugins/toolGeometry';
import type { Tool, ToolGeometry } from '../../tools/Tool';
import { resolveToolTab } from '../../tools/tabs';

/** First-level types, left to right on the bottom bar. Modify is separate and selection-only. */
export const PANEL_TYPE_ORDER: readonly Exclude<ToolGeometry, 'modify'>[] = [
  'select',
  'linear',
  'point',
  'area',
  'grids',
  'annotation',
];

/** Discipline order inside a flyout. Unknown plugin tabs follow, first-seen. */
const DISCIPLINE_ORDER = [
  'apex.building',
  'apex.engineering',
  'apex.spaces',
  'apex.site',
  'apex.basics',
  'apex.annotate',
];

export interface ToolPanelGroup {
  /** Tool tab id, or '' when the tools declare no discipline. */
  id: string;
  /** Catalog label; the shell translates known tab ids. */
  label: string;
  tools: Tool[];
}

export interface ToolPanelSection {
  id: ToolGeometry;
  groups: ToolPanelGroup[];
}

export interface ToolPanelModel {
  types: ToolPanelSection[];
  modify: ToolPanelSection | null;
}

function groupsFor(tools: readonly Tool[]): ToolPanelGroup[] {
  const buckets = new Map<string, ToolPanelGroup>();
  const seen: string[] = [];
  for (const tool of tools) {
    const tab = tool.tab ? resolveToolTab(tool.tab) : null;
    const id = tab?.id ?? '';
    let group = buckets.get(id);
    if (!group) {
      group = { id, label: tab?.label ?? '', tools: [] };
      buckets.set(id, group);
      seen.push(id);
    }
    group.tools.push(tool);
  }
  const rank = (id: string) => {
    const known = DISCIPLINE_ORDER.indexOf(id);
    if (known !== -1) return known;
    return DISCIPLINE_ORDER.length + seen.indexOf(id);
  };
  return [...buckets.values()].sort((a, b) => rank(a.id) - rank(b.id) || a.id.localeCompare(b.id));
}

function section(byType: ReadonlyMap<ToolGeometry, Tool[]>, id: ToolGeometry): ToolPanelSection | null {
  const tools = byType.get(id);
  if (!tools || tools.length === 0) return null;
  return { id, groups: groupsFor(tools) };
}

/**
 * Group visible tools by geometric type, then by discipline (tool tab).
 * Pure and allocation-only — safe to call on each tools-list change.
 */
export function buildToolPanel(tools: readonly Tool[]): ToolPanelModel {
  const byType = new Map<ToolGeometry, Tool[]>();
  for (const tool of tools) {
    const geometry = resolveToolGeometry(tool);
    if (!geometry) continue;
    const list = byType.get(geometry);
    if (list) list.push(tool);
    else byType.set(geometry, [tool]);
  }
  const types: ToolPanelSection[] = [];
  for (const id of PANEL_TYPE_ORDER) {
    const next = section(byType, id);
    if (next) types.push(next);
  }
  return { types, modify: section(byType, 'modify') };
}

/** Modify appears while something is selected or a modify tool is running. */
export function showModifyPanel(selectedCount: number, activeToolId: string, tools: readonly Tool[]): boolean {
  if (selectedCount > 0) return true;
  return tools.some((tool) => tool.id === activeToolId && resolveToolGeometry(tool) === 'modify');
}
