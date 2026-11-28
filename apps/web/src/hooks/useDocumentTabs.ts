import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { SceneDto } from '../types';
import { reconcileDocumentTabs } from '../ui/documentTabs';
import type { DocumentTab } from '../ui/ViewTabBar';

const TABS_KEY = 'apex.documentTabs';

function loadTabs(): DocumentTab[] {
  try {
    const raw = localStorage.getItem(TABS_KEY);
    if (!raw) return [];
    return JSON.parse(raw) as DocumentTab[];
  } catch {
    return [];
  }
}

function storeTabs(tabs: DocumentTab[]): void {
  try {
    localStorage.setItem(TABS_KEY, JSON.stringify(tabs));
  } catch {
    /* ignore */
  }
}

export function useDocumentTabs(scene: SceneDto | null) {
  const [openTabs, setOpenTabs] = useState<DocumentTab[]>(loadTabs);
  const [activeTab, setActiveTab] = useState<DocumentTab | null>(null);
  const [splitTab, setSplitTab] = useState<DocumentTab | null>(null);
  const [splitEnabled, setSplitEnabled] = useState(false);

  const views = scene?.views ?? [];
  const sheets = scene?.sheets ?? [];
  // Seed an empty strip once. Closing the last tab must not open it again.
  const seedIfEmptyRef = useRef(openTabs.length === 0);
  if (openTabs.length > 0) seedIfEmptyRef.current = false;

  // Adjust during render so the first paint after a project replace already
  // shows the new plan and 3D tabs, not the previous document's ids.
  const pending = reconcileDocumentTabs(
    openTabs,
    activeTab,
    splitTab,
    views,
    sheets,
    scene?.active_level_id ?? null,
    seedIfEmptyRef.current,
  );
  if (pending) {
    setOpenTabs(pending.open);
    setActiveTab(pending.active);
    setSplitTab(pending.split);
  } else if (scene && activeTab == null && openTabs.length > 0) {
    setActiveTab(openTabs[0] ?? null);
  }

  useEffect(() => {
    storeTabs(openTabs);
  }, [openTabs]);

  const openTab = useCallback((tab: DocumentTab) => {
    setOpenTabs((prev) => {
      if (prev.some((t) => t.kind === tab.kind && t.id === tab.id)) return prev;
      return [...prev, tab];
    });
    setActiveTab(tab);
  }, []);

  const closeTab = useCallback(
    (tab: DocumentTab) => {
      setOpenTabs((prev) => prev.filter((t) => !(t.kind === tab.kind && t.id === tab.id)));
      if (activeTab?.kind === tab.kind && activeTab.id === tab.id) {
        const remaining = openTabs.filter((t) => !(t.kind === tab.kind && t.id === tab.id));
        setActiveTab(remaining[0] ?? null);
      }
      if (splitTab?.kind === tab.kind && splitTab.id === tab.id) {
        setSplitTab(null);
        setSplitEnabled(false);
      }
    },
    [activeTab, openTabs, splitTab],
  );

  const toggleSplit = useCallback(() => {
    setSplitEnabled((on) => {
      if (on) return false;
      const second = openTabs.find(
        (t) => !(activeTab && t.kind === activeTab.kind && t.id === activeTab.id),
      );
      setSplitTab(second ?? null);
      return Boolean(second);
    });
  }, [activeTab, openTabs]);

  const activeIsView = activeTab?.kind === 'view';

  const activeViewId = activeTab?.kind === 'view' ? activeTab.id : null;
  const activeSheetId = activeTab?.kind === 'sheet' ? activeTab.id : null;

  const activeSheet = useMemo(
    () => sheets.find((s) => s.id === activeSheetId) ?? null,
    [activeSheetId, sheets],
  );

  return {
    openTabs,
    activeTab,
    splitTab,
    splitEnabled,
    activeIsView,
    activeViewId,
    activeSheet,
    openTab,
    closeTab,
    setActiveTab,
    toggleSplit,
    views,
    sheets,
  };
}
