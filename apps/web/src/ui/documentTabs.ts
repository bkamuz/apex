import type { SheetDto, ViewDto } from '../types';
import type { DocumentTab } from './ViewTabBar';

export interface DocumentTabBinding {
  open: DocumentTab[];
  active: DocumentTab | null;
  split: DocumentTab | null;
}

function planLevelId(view: ViewDto): string | null {
  return view.kind.kind === 'plan' ? view.kind.level_id : null;
}

/** Plan for the active storey, plus the 3D view when the document has one. */
export function defaultViewTabs(
  views: readonly ViewDto[],
  activeLevelId: string | null,
): DocumentTab[] {
  if (views.length === 0) return [];
  const plans = views.filter((view) => view.kind.kind === 'plan');
  const plan =
    plans.find((view) => planLevelId(view) === activeLevelId) ?? plans[0] ?? views[0];
  const threeD = views.find((view) => view.kind.kind === 'three_d');
  const tabs: DocumentTab[] = [{ kind: 'view', id: plan.id }];
  if (threeD && threeD.id !== plan.id) tabs.push({ kind: 'view', id: threeD.id });
  return tabs;
}

function tabExists(
  tab: DocumentTab,
  views: readonly ViewDto[],
  sheets: readonly SheetDto[],
): boolean {
  if (tab.kind === 'view') return views.some((view) => view.id === tab.id);
  if (tab.kind === 'sheet') return sheets.some((sheet) => sheet.id === tab.id);
  const exhaustive: never = tab;
  return exhaustive;
}

function sameTab(a: DocumentTab | null, b: DocumentTab | null): boolean {
  if (a == null || b == null) return a === b;
  return a.kind === b.kind && a.id === b.id;
}

/**
 * Open tabs remember ids. A replaced project (sample, new, open) has new
 * ids, so those tabs must be dropped or every label falls back to "View"
 * and a click never finds a camera to apply.
 *
 * Returns null when every open tab still belongs to this document.
 */
export function reconcileDocumentTabs(
  open: readonly DocumentTab[],
  active: DocumentTab | null,
  split: DocumentTab | null,
  views: readonly ViewDto[],
  sheets: readonly SheetDto[],
  activeLevelId: string | null,
  seedIfEmpty = false,
): DocumentTabBinding | null {
  if (views.length === 0 && sheets.length === 0) return null;
  if (open.length === 0) {
    if (!seedIfEmpty) return null;
    const seeded = defaultViewTabs(views, activeLevelId);
    if (seeded.length === 0) return null;
    return { open: seeded, active: seeded[0] ?? null, split: seeded[1] ?? null };
  }
  const live = open.filter((tab) => tabExists(tab, views, sheets));
  if (live.length === open.length) return null;
  const viewLeft = live.some((tab) => tab.kind === 'view');
  const seeded = viewLeft ? [] : defaultViewTabs(views, activeLevelId);
  const nextOpen = [...seeded, ...live];
  const still = (tab: DocumentTab | null) =>
    tab != null && nextOpen.some((item) => item.kind === tab.kind && item.id === tab.id);
  const nextActive = still(active) ? active : (nextOpen[0] ?? null);
  const nextSplit = still(split)
    ? split
    : (nextOpen.find((tab) => !sameTab(tab, nextActive)) ?? null);
  return { open: nextOpen, active: nextActive, split: nextSplit };
}
