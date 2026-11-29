import type { ToolGeometry } from '../../tools/Tool';

const TYPE_KEY = 'apex.toolPanel.type';
const COLLAPSED_KEY = 'apex.toolPanel.collapsed';

const TYPES = new Set<ToolGeometry>([
  'select',
  'linear',
  'point',
  'area',
  'grids',
  'annotation',
  'modify',
]);

export function loadToolPanelType(storage: Pick<Storage, 'getItem'> | undefined): ToolGeometry | null {
  try {
    const value = storage?.getItem(TYPE_KEY);
    return value && TYPES.has(value as ToolGeometry) ? (value as ToolGeometry) : null;
  } catch {
    return null;
  }
}

export function saveToolPanelType(storage: Pick<Storage, 'setItem'> | undefined, id: ToolGeometry): void {
  try {
    storage?.setItem(TYPE_KEY, id);
  } catch {
    /* storage unavailable */
  }
}

export function loadToolPanelCollapsed(storage: Pick<Storage, 'getItem'> | undefined): boolean {
  try {
    return storage?.getItem(COLLAPSED_KEY) === '1';
  } catch {
    return false;
  }
}

export function saveToolPanelCollapsed(storage: Pick<Storage, 'setItem'> | undefined, collapsed: boolean): void {
  try {
    storage?.setItem(COLLAPSED_KEY, collapsed ? '1' : '0');
  } catch {
    /* storage unavailable */
  }
}
