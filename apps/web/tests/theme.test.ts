import { test } from "node:test";
import assert from "node:assert/strict";
import {
  createThemeStore,
  loadThemePreference,
  resolveTheme,
  THEME_STORAGE_KEY,
  VIEWPORT_THEMES,
} from "../src/theme/theme.ts";
import { PLAN_STYLES, cutFillFor } from "../src/viewport/planStyle.ts";

function memStorage() {
  const m = new Map<string, string>();
  return {
    m,
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
  };
}

function fakeMedia(matches: boolean) {
  let cb: ((e: { matches: boolean }) => void) | null = null;
  return {
    matches,
    addEventListener: (_t: "change", f: (e: { matches: boolean }) => void) =>
      void (cb = f),
    fire: (m: boolean) => cb?.({ matches: m }),
  };
}

test("resolveTheme honours explicit choice and system", () => {
  assert.equal(resolveTheme("light", true), "light");
  assert.equal(resolveTheme("dark", false), "dark");
  assert.equal(resolveTheme("system", true), "dark");
  assert.equal(resolveTheme("system", false), "light");
});

test("default preference is Light; invalid values fall back to Light", () => {
  const st = memStorage();
  assert.equal(loadThemePreference(st), "light");
  st.setItem(THEME_STORAGE_KEY, "neon");
  assert.equal(loadThemePreference(st), "light");
  assert.equal(loadThemePreference(undefined), "light");
});

test("store persists choice and notifies subscribers", () => {
  const st = memStorage();
  const store = createThemeStore({ storage: st, media: fakeMedia(true) });
  const seen: string[] = [];
  store.subscribe((r, p) => seen.push(`${p}:${r}`));
  store.setPreference("light");
  assert.equal(st.m.get(THEME_STORAGE_KEY), "light");
  store.toggle();
  assert.equal(store.preference(), "dark");
  assert.deepEqual(seen, ["light:light", "dark:dark"]);
  assert.equal(createThemeStore({ storage: st }).preference(), "dark");
});

test("System follows prefers-color-scheme changes; explicit choice ignores them", () => {
  const media = fakeMedia(false);
  const store = createThemeStore({ storage: memStorage(), media });
  const seen: string[] = [];
  store.subscribe((r) => seen.push(r));
  store.setPreference("system");
  assert.equal(store.resolved(), "light");
  media.fire(true);
  assert.equal(store.resolved(), "dark");
  store.setPreference("light");
  media.fire(false);
  media.fire(true);
  assert.deepEqual(seen, ["light", "dark", "light"]);
});

function lin(c: number): number {
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}
function luma(rgb: readonly number[]): number {
  return 0.2126 * lin(rgb[0]!) + 0.7152 * lin(rgb[1]!) + 0.0722 * lin(rgb[2]!);
}
function contrast(a: readonly number[], b: readonly number[]): number {
  const hi = Math.max(luma(a), luma(b));
  const lo = Math.min(luma(a), luma(b));
  return (hi + 0.05) / (lo + 0.05);
}

test("palettes: light plan = black poche on paper, dark plan = light poche on dark", () => {
  assert.deepEqual(cutFillFor(undefined, "light"), [0, 0, 0, 1]);
  assert.ok(PLAN_STYLES.dark.cutFill[0] > 0.7);
  assert.ok(
    PLAN_STYLES.dark.paper[0] < 0.2 && PLAN_STYLES.light.paper[0] > 0.85,
  );
  assert.ok(
    VIEWPORT_THEMES.light.clear[0] > 0.8 && VIEWPORT_THEMES.dark.clear[0] < 0.2,
  );
});

test("light sheet keeps plan ink, selection, hover and grid readable", () => {
  const paper = PLAN_STYLES.light.paper;
  const grid = PLAN_STYLES.light.gridLine;
  const blended = [
    grid[0] * grid[3] + paper[0] * (1 - grid[3]),
    grid[1] * grid[3] + paper[1] * (1 - grid[3]),
    grid[2] * grid[3] + paper[2] * (1 - grid[3]),
  ];
  assert.ok(contrast(paper, PLAN_STYLES.light.edge) >= 7, "plan edges");
  assert.ok(contrast(paper, PLAN_STYLES.light.select) >= 3, "selection");
  assert.ok(contrast(paper, PLAN_STYLES.light.hover) >= 3, "hover");
  assert.ok(contrast(paper, PLAN_STYLES.light.gridAxis) >= 4, "grid axes");
  assert.ok(contrast(paper, blended) >= 1.6, "grid lines");
  assert.ok(contrast(paper, PLAN_STYLES.light.construction) >= 3, "construction");
  assert.ok(contrast(VIEWPORT_THEMES.light.clear, VIEWPORT_THEMES.light.edge) >= 7, "3d edges");
});
