export type BrowserGroupBy = 'kind' | 'category' | 'level' | 'profile' | 'none';
export type BrowserSortBy = 'name' | 'kind' | 'category';
export type BrowserDensity = 'comfortable' | 'compact';
/** What the quiet second line says. `auto` follows the grouping. */
export type BrowserDetail = 'auto' | 'level' | 'type' | 'none';
/** Model-tab buckets the user can show or hide. */
export type BrowserKindShow = 'instance' | 'space' | 'datum';

export const BROWSER_KIND_SHOWS: readonly BrowserKindShow[] = ['instance', 'space', 'datum'];

const GROUPS: readonly BrowserGroupBy[] = ['kind', 'category', 'level', 'profile', 'none'];
const SORTS: readonly BrowserSortBy[] = ['name', 'kind', 'category'];
const DENSITIES: readonly BrowserDensity[] = ['comfortable', 'compact'];
const DETAILS: readonly BrowserDetail[] = ['auto', 'level', 'type', 'none'];

export interface BrowserViewPrefs {
  groupBy: BrowserGroupBy;
  sortBy: BrowserSortBy;
  density: BrowserDensity;
  detail: BrowserDetail;
  /** Empty hides every model bucket. Missing storage means all of them. */
  show: BrowserKindShow[];
  collapsed: Partial<Record<BrowserGroupBy, string[]>>;
}

export const BROWSER_VIEW_DEFAULT: BrowserViewPrefs = {
  groupBy: 'category',
  sortBy: 'name',
  density: 'comfortable',
  detail: 'auto',
  show: [...BROWSER_KIND_SHOWS],
  collapsed: {},
};

export function kindBucket(kind: string): BrowserKindShow | null {
  switch (kind) {
    case 'instance':
      return 'instance';
    case 'space':
      return 'space';
    case 'reference':
    case 'grid_axis':
    case 'construction_line':
    case 'section_cut':
      return 'datum';
    case 'type':
    case 'component_def':
      return null;
    default:
      return null;
  }
}

export function passesKindFilter(kind: string, show: readonly BrowserKindShow[]): boolean {
  const bucket = kindBucket(kind);
  if (bucket === null) return true;
  return show.includes(bucket);
}

function cleanMeta(value: string): string {
  const text = value.trim();
  if (!text || text === '—' || text === '-') return '';
  return text;
}

/**
 * Quiet subtitle under the name.
 * Automatic mode does not repeat the group header: a level group shows the
 * type, every other group shows the level.
 */
export function browserDetailText(
  item: { name: string; levelName: string; profileName: string },
  detail: BrowserDetail,
  groupBy: BrowserGroupBy,
): string {
  const mode = detail === 'auto' ? (groupBy === 'level' ? 'type' : 'level') : detail;
  if (mode === 'none') return '';
  const text = cleanMeta(mode === 'type' ? item.profileName : item.levelName);
  if (!text || text === item.name.trim()) return '';
  return text;
}

export function parseBrowserViewPrefs(raw: string | null): BrowserViewPrefs {
  if (!raw) return { ...BROWSER_VIEW_DEFAULT, show: [...BROWSER_KIND_SHOWS], collapsed: {} };
  try {
    const v = JSON.parse(raw) as Partial<BrowserViewPrefs>;
    const show = Array.isArray(v.show)
      ? v.show.filter((entry): entry is BrowserKindShow =>
          (BROWSER_KIND_SHOWS as readonly string[]).includes(entry),
        )
      : [...BROWSER_KIND_SHOWS];
    return {
      groupBy: GROUPS.includes(v.groupBy as BrowserGroupBy)
        ? (v.groupBy as BrowserGroupBy)
        : BROWSER_VIEW_DEFAULT.groupBy,
      sortBy: SORTS.includes(v.sortBy as BrowserSortBy)
        ? (v.sortBy as BrowserSortBy)
        : BROWSER_VIEW_DEFAULT.sortBy,
      density: DENSITIES.includes(v.density as BrowserDensity)
        ? (v.density as BrowserDensity)
        : BROWSER_VIEW_DEFAULT.density,
      detail: DETAILS.includes(v.detail as BrowserDetail)
        ? (v.detail as BrowserDetail)
        : BROWSER_VIEW_DEFAULT.detail,
      show,
      collapsed:
        v.collapsed && typeof v.collapsed === 'object' ? v.collapsed : {},
    };
  } catch {
    return { ...BROWSER_VIEW_DEFAULT, show: [...BROWSER_KIND_SHOWS], collapsed: {} };
  }
}
