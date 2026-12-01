/**
 * End-to-end check of the Rust -> WASM -> WebGL2 flow.
 *
 * Exercises every first-party plugin tool, edits one through the
 * schema-driven inspector (including switching a column's profile), and
 * installs a user component at runtime to prove the extension path works
 * in a real browser.
 */
import { chromium, devices } from 'playwright';
import { mkdirSync } from 'fs';

const OUT = process.env.APEX_SMOKE_OUT ?? '/opt/cursor/artifacts/screenshots';
const BASE = process.env.APEX_SMOKE_URL ?? 'http://localhost:5173/';

mkdirSync(OUT, { recursive: true });

const failures = [];
function check(label, condition, detail = '') {
  if (condition) {
    console.log(`  ok   ${label}`);
  } else {
    console.log(`  FAIL ${label}${detail ? ` — ${detail}` : ''}`);
    failures.push(label);
  }
}

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });

page.on('console', (msg) => {
  if (msg.type() === 'error') console.log('CONSOLE', msg.type(), msg.text());
});
page.on('pageerror', (err) => console.log('PAGEERROR', err.message));

await page.addInitScript(() => {
  // Clear leftover documents once per tab; keep them across reload so save/load can be checked.
  // Dismiss getting-started so the house sample does not auto-load (smoke builds from empty).
  if (!sessionStorage.getItem('apex.smoke')) {
    localStorage.removeItem('apex.project');
    localStorage.removeItem('apex.browser');
    localStorage.removeItem('apex.categoryPlacement');
    localStorage.setItem('apex.gettingStarted.dismissed', '1');
    sessionStorage.setItem('apex.smoke', '1');
  }
});

await page.goto(BASE, { waitUntil: 'networkidle' });
await page.waitForSelector('canvas');
await page.waitForTimeout(1200);
await page.screenshot({ path: `${OUT}/apex-01-load.png`, fullPage: true });

const canvas = page.getByTestId('viewport-canvas');
const box = await canvas.boundingBox();
if (!box) throw new Error('no canvas');

async function clickCanvas(nx, ny) {
  await page.mouse.click(box.x + box.width * nx, box.y + box.height * ny);
  await page.waitForTimeout(160);
}

/** Two-click wall segment; Esc clears chain state for the next segment. */
async function placeWallLine(nx1, ny1, nx2, ny2) {
  await clickCanvas(nx1, ny1);
  await clickCanvas(nx2, ny2);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(120);
}

/** English tool label → geometric type on the floating panel. */
const TOOL_TYPE = {
  Select: 'select',
  Wall: 'linear',
  Beam: 'linear',
  Stair: 'linear',
  Pipe: 'linear',
  Duct: 'linear',
  'Cable tray': 'linear',
  Column: 'point',
  Door: 'point',
  Window: 'point',
  Gate: 'point',
  Bench: 'point',
  Tree: 'point',
  Light: 'point',
  Furniture: 'point',
  Custom: 'point',
  Slab: 'area',
  Roof: 'area',
  'Slab opening': 'area',
  Space: 'area',
  'By walls': 'area',
  Level: 'grids',
  Point: 'grids',
  Plane: 'grids',
  'Construction line': 'grids',
  Grid: 'grids',
  Section: 'grids',
  Dimension: 'annotation',
  Text: 'annotation',
  Move: 'modify',
  Copy: 'modify',
  Parent: 'modify',
  'No parent': 'modify',
  Boolean: 'modify',
};

/** English tool label → command id (`data-testid="tool-${id}"`). */
const TOOL_ID = {
  Select: 'select',
  Wall: 'place:apex.wall',
  Beam: 'place:apex.beam',
  Stair: 'place:apex.stair',
  Pipe: 'place:apex.pipe',
  Duct: 'place:apex.duct',
  'Cable tray': 'place:apex.cable_tray',
  Column: 'place:apex.column',
  Door: 'place:apex.door',
  Window: 'place:apex.window',
  Gate: 'place:apex.gate',
  Bench: 'place:apex.bench',
  Tree: 'place:apex.tree',
  Light: 'place:apex.light',
  Furniture: 'place:category:furniture',
  Custom: 'place:category:custom',
  Slab: 'place:apex.slab',
  Roof: 'place:apex.roof',
  'Slab opening': 'place:apex.slab_opening',
  Space: 'space',
  'By walls': 'detect-rooms',
  Level: 'level',
  Point: 'ref-point',
  Plane: 'ref-plane',
  'Construction line': 'construction-line',
  Grid: 'grid-axis',
  Section: 'section-cut',
  Dimension: 'apex.dimension',
  Text: 'apex.text_note',
  Move: 'apex.move',
  Copy: 'apex.copy',
  Parent: 'apex.parent',
  'No parent': 'apex.detach',
  Boolean: 'apex.booleanTool',
};

async function openType(id) {
  const fly = page.getByTestId('tool-flyout');
  const open = (await fly.count()) > 0 ? await fly.getAttribute('data-type') : null;
  if (open === id) return;
  await page.getByTestId(`tool-type-${id}`).click();
  await page.waitForSelector(`[data-testid="tool-flyout"][data-type="${id}"]`);
}

async function closeFlyout() {
  const fly = page.getByTestId('tool-flyout');
  if ((await fly.count()) === 0) return;
  const type = await fly.getAttribute('data-type');
  if (type) await page.getByTestId(`tool-type-${type}`).click();
  await page.waitForTimeout(40);
}

async function useTool(name) {
  const type = TOOL_TYPE[name];
  const id = TOOL_ID[name];
  if (type && id) {
    const typeBtn = page.getByTestId(`tool-type-${type}`);
    if ((await typeBtn.count()) > 0) {
      await openType(type);
      await page.locator(`[data-testid="tool-flyout"][data-type="${type}"]`).getByTestId(`tool-${id}`).click();
      await page.waitForTimeout(120);
      return;
    }
  }
  const btn = page.getByRole('button', { name, exact: true });
  if ((await btn.count()) > 0 && (await btn.first().isVisible())) {
    await btn.first().click();
  } else {
    // Selection-dependent commands live in the palette when nothing is selected.
    await page.keyboard.press('Control+k');
    await page.getByTestId('palette-input').fill(name);
    await page.waitForTimeout(60);
    await page.keyboard.press('Enter');
  }
  await page.waitForTimeout(120);
}

async function isTreeItemSelected(kind, index = 0) {
  const cls = await page.locator(`[data-kind="${kind}"]`).nth(index).getAttribute('class');
  return cls?.includes('selected') ?? false;
}

async function isNamedItemSelected(kind, name) {
  return (await page.locator(`[data-kind="${kind}"].selected`).filter({ hasText: name }).count()) >= 1;
}

const elementCount = () => page.locator('[data-kind="instance"]').count();
const contextNames = () =>
  page.locator('.context-bar button').evaluateAll((els) => els.map((e) => (e.getAttribute('aria-label') || e.textContent || '').trim()));

const PANEL_TYPES = ['select', 'linear', 'point', 'area', 'grids', 'annotation', 'modify'];

async function flyoutLabels() {
  return page.locator('[data-testid="tool-flyout"] button').evaluateAll((els) =>
    els.map((e) => (e.getAttribute('aria-label') || e.textContent || '').trim()),
  );
}

/** Every tool currently offered on the panel (opens each type flyout). */
async function panelNames() {
  const names = [];
  for (const id of PANEL_TYPES) {
    if ((await page.getByTestId(`tool-type-${id}`).count()) === 0) continue;
    await openType(id);
    names.push(...(await flyoutLabels()));
  }
  await closeFlyout();
  return names;
}

async function toolbarHasTool(name) {
  const names = await panelNames();
  return names.includes(name);
}

// --- 1. Geometric types; selection commands only with a selection ---
console.log('\n[1] floating tool panel by geometric type');
check('ribbon is gone', (await page.locator('.tools-tabs, .tools-bar').count()) === 0);
check('tool panel is floating over the viewport', (await page.getByTestId('tool-panel').count()) === 1);

function overlaps(a, b) {
  return a.left < b.right - 1 && a.right > b.left + 1 && a.top < b.bottom - 1 && a.bottom > b.top + 1;
}
const chromeBox = async (sel) =>
  page.locator(sel).evaluate((el) => {
    const r = el.getBoundingClientRect();
    return { top: r.top, left: r.left, right: r.right, bottom: r.bottom, width: r.width, height: r.height };
  });
const canvasBox = await chromeBox('[data-testid="viewport-canvas"]');
const pillBox = await chromeBox('[data-testid="view-controls"]');
const panelBox = await chromeBox('[data-testid="tool-panel"]');
const railBox = await chromeBox('.tool-panel-rail');
const statusBox = await chromeBox('[data-testid="statusbar"]');
const contextBox = await chromeBox('[data-testid="context-bar"]');
const pillMid = (pillBox.left + pillBox.right) / 2;
const canvasMid = (canvasBox.left + canvasBox.right) / 2;
check(
  'view pill is centered at the top of the canvas',
  Math.abs(pillMid - canvasMid) < 48 &&
    pillBox.top >= canvasBox.top - 1 &&
    pillBox.top < canvasBox.top + 96 &&
    pillBox.bottom < canvasBox.top + canvasBox.height * 0.4,
  `pill top ${pillBox.top} canvas top ${canvasBox.top}`,
);
check(
  'view pill does not cover the context strip',
  pillBox.top >= contextBox.bottom - 2,
  `pill ${pillBox.top} context ${contextBox.bottom}`,
);
check(
  'tool panel sits on the bottom of the canvas',
  railBox.top > canvasBox.top + canvasBox.height * 0.55 && railBox.bottom <= canvasBox.bottom + 1 && railBox.bottom > canvasBox.bottom - 96,
  `rail ${railBox.top}-${railBox.bottom} canvas ${canvasBox.bottom}`,
);
check(
  'tool panel stays above the status bar',
  panelBox.bottom <= statusBox.top + 1,
  `panel ${panelBox.bottom} status ${statusBox.top}`,
);
const startedIn3d = (await page.getByTestId('camera-gizmo').count()) === 1;
if (!startedIn3d) {
  await page.getByTestId('view-3d').click();
  await page.waitForSelector('[data-testid="camera-gizmo"]');
}
const gizmoBox = await chromeBox('[data-testid="camera-gizmo"]');
const gizmoCanvas = await chromeBox('[data-testid="viewport-canvas"]');
const gizmoRail = await chromeBox('.tool-panel-rail');
const gizmoStatus = await chromeBox('[data-testid="statusbar"]');
check(
  'gizmo sits near the canvas right edge',
  gizmoCanvas.right - gizmoBox.right <= 20 && gizmoBox.right <= gizmoCanvas.right + 1,
  `gap ${gizmoCanvas.right - gizmoBox.right}`,
);
check('gizmo does not cover the tool bar', !overlaps(gizmoBox, gizmoRail));
check('gizmo does not cover the status bar', gizmoBox.bottom <= gizmoStatus.top + 1);
check('gizmo stays inside the canvas', gizmoBox.bottom <= gizmoCanvas.bottom + 1 && gizmoBox.top >= gizmoCanvas.top);
if (!startedIn3d) {
  await page.getByTestId('view-plan').click();
  await page.waitForTimeout(150);
  check('plan hides the gizmo', (await page.getByTestId('camera-gizmo').count()) === 0);
}
for (const [id, label] of [
  ['select', 'Select'],
  ['linear', 'Linear'],
  ['point', 'Point'],
  ['area', 'Area'],
  ['grids', 'Grids & levels'],
  ['annotation', 'Annotation'],
]) {
  const btn = page.getByTestId(`tool-type-${id}`);
  check(`${label} type exists`, (await btn.count()) === 1);
  check(`${label} type label`, ((await btn.getAttribute('aria-label')) ?? '').trim() === label);
}
check('modify hidden without a selection', (await page.getByTestId('tool-type-modify').count()) === 0);

await openType('linear');
const flyBox = await page.getByTestId('tool-flyout').boundingBox();
const railAfter = await page.locator('.tool-panel-rail').boundingBox();
const view = page.viewportSize();
check(
  'type flyout opens upward and stays on screen',
  !!flyBox &&
    !!railAfter &&
    flyBox.y + flyBox.height <= railAfter.y + 2 &&
    flyBox.y >= 0 &&
    flyBox.x >= -1 &&
    !!view &&
    flyBox.x + flyBox.width <= view.width + 1,
  flyBox ? `x ${Math.round(flyBox.x)} y ${Math.round(flyBox.y)} h ${Math.round(flyBox.height)} rail ${Math.round(railAfter?.y ?? -1)}` : 'missing',
);
const linearTools = await flyoutLabels();
console.log('  linear:', linearTools.join(' | '));
for (const expected of ['Wall', 'Beam', 'Stair', 'Pipe', 'Duct', 'Cable tray']) {
  check(`"${expected}" on Linear`, linearTools.includes(expected));
}
check('linear groups building and engineering', (await page.getByTestId('tool-group-linear-apex.building').count()) === 1 && (await page.getByTestId('tool-group-linear-apex.engineering').count()) === 1);
const buildingLinear = await page.getByTestId('tool-group-linear-apex.building').locator('button').evaluateAll((els) => els.map((e) => e.getAttribute('aria-label')));
check('Pipe is in Engineering, not Building', !buildingLinear.includes('Pipe') && linearTools.includes('Pipe'));
check('Pitched roof is a Roof genus, not its own button', !linearTools.includes('Pitched roof'));

await openType('point');
const pointTools = await flyoutLabels();
console.log('  point:', pointTools.join(' | '));
for (const expected of ['Column', 'Door', 'Window', 'Gate']) {
  check(`"${expected}" on Point`, pointTools.includes(expected));
}
check('legacy fence is not on the panel', !pointTools.includes('Fence') && !linearTools.includes('Fence'));

await openType('area');
const areaTools = await flyoutLabels();
console.log('  area:', areaTools.join(' | '));
for (const expected of ['Slab', 'Roof', 'Slab opening', 'Space', 'By walls']) {
  check(`"${expected}" on Area`, areaTools.includes(expected));
}
check('Pitched roof is not an Area button', !areaTools.includes('Pitched roof'));

await openType('grids');
const gridTools = await flyoutLabels();
console.log('  grids:', gridTools.join(' | '));
for (const expected of ['Level', 'Point', 'Plane', 'Construction line', 'Grid', 'Section']) {
  check(`"${expected}" on Grids & levels`, gridTools.includes(expected));
}
check('one point tool', gridTools.filter((name) => name === 'Point').length === 1);

await openType('annotation');
const noteTools = await flyoutLabels();
for (const expected of ['Dimension', 'Text']) {
  check(`"${expected}" on Annotation`, noteTools.includes(expected));
}
await page.keyboard.press('Escape');
await page.waitForTimeout(40);
check('Esc closes the flyout', (await page.getByTestId('tool-flyout').count()) === 0);

const offered = [...linearTools, ...pointTools, ...areaTools, ...gridTools, ...noteTools];
for (const absent of ['Move', 'Copy', 'Parent', 'No parent', 'Boolean']) {
  check(`"${absent}" hidden without a selection`, !offered.includes(absent));
}
check('Thin lines stay on the status bar', (await page.getByTestId('toggle-thin-lines-status').count()) === 1);
check('View pill kept', (await page.getByTestId('view-controls').count()) === 1);
check('IFC export button exists', (await page.getByTestId('export-apex.ifc').count()) === 1);
check('arc wall is not a second tool', !offered.includes('Arc wall'));
check('round is not a second column tool', !offered.includes('Round column'));
check('draw modes hide until Wall is active', !offered.includes('Line') && !offered.includes('Arc'));

console.log('\n[1b] command palette and two-letter shortcuts');
await page.keyboard.press('Control+k');
await page.waitForTimeout(120);
check('Ctrl K opens the palette', (await page.getByTestId('command-palette').count()) === 1);
await page.getByTestId('palette-input').fill('стена');
await page.waitForTimeout(80);
check('palette finds Wall by Russian name', (await page.getByTestId('palette-cmd-tool:place:apex.wall').count()) === 1);
await page.keyboard.press('Escape');
await page.waitForTimeout(80);
check('Esc closes the palette', (await page.getByTestId('command-palette').count()) === 0);
await canvas.hover({ position: { x: box.width * 0.1, y: box.height * 0.1 } });
await page.keyboard.press('w');
await page.keyboard.press('a');
await page.waitForTimeout(150);
check('WA activates Wall', (await page.getByTestId('ctx-genus-species').count()) === 1);
check('context bar shows chain for walls', (await page.getByTestId('ctx-chain').count()) === 1);
await page.keyboard.press('Escape');
await useTool('Select');

// Light MEP placement from the Engineering tab, then undo so later counts stay stable.
const beforePipe = await elementCount();
await useTool('Pipe');
await clickCanvas(0.22, 0.35);
await clickCanvas(0.38, 0.35);
await canvas.dblclick({ position: { x: box.width * 0.38, y: box.height * 0.35 } });
await page.waitForTimeout(300);
check('pipe placed from Engineering tab', (await elementCount()) === beforePipe + 1);
await page.getByTestId('undo').click();
await page.waitForTimeout(300);
check('pipe placement undone for clean slate', (await elementCount()) === beforePipe);

// --- 2. Place a room with the two-point Wall / Line gesture ----------------
console.log('\n[2] wall placement (line mode)');
await useTool('Wall');
const wallModes = await contextNames();
console.log('  wall toolbar:', wallModes.join(' | '));
check('Line mode is available', wallModes.includes('Line'));
check('Arc mode is available', wallModes.includes('Arc'));
check('Polyline mode is available', wallModes.includes('Polyline'));
await page.getByRole('button', { name: 'Line', exact: true }).click();
// Chained wall rectangle (shared corners); snap start to close the loop.
await clickCanvas(0.32, 0.5);
await clickCanvas(0.58, 0.5);
await clickCanvas(0.58, 0.68);
await clickCanvas(0.32, 0.68);
await clickCanvas(0.32, 0.5);
await page.waitForTimeout(200);
const afterWalls = await elementCount();
check('four walls placed', afterWalls === 4, `got ${afterWalls}`);
// Rectangle corners auto-join (miter extensions). Capture joined room mesh.
await page.screenshot({ path: `${OUT}/apex-path-joins-room-corners.png`, fullPage: true });

// --- 2b. Explicit L-corner + T-junction for join visuals -------------------
console.log('\n[2b] universal path joins (L-corner + T)');
const beforeJoins = await elementCount();
await useTool('Wall');
await page.getByRole('button', { name: 'Line', exact: true }).click();
// L-corner (two walls meeting at a right angle)
await placeWallLine(0.18, 0.28, 0.38, 0.28);
await placeWallLine(0.38, 0.28, 0.38, 0.48);
await page.waitForTimeout(250);
check('L-corner walls placed', (await elementCount()) === beforeJoins + 2);
await page.screenshot({ path: `${OUT}/apex-path-joins-l-corner.png`, fullPage: true });

// T-junction: host span + stem into mid-edge
await placeWallLine(0.15, 0.72, 0.45, 0.72);
await placeWallLine(0.30, 0.58, 0.30, 0.72);
await page.waitForTimeout(250);
check('T-junction walls placed', (await elementCount()) === beforeJoins + 4);
await page.screenshot({ path: `${OUT}/apex-path-joins-t-junction.png`, fullPage: true });
// Undo the four join-demo walls so later absolute element counts stay stable.
for (let i = 0; i < 4; i++) {
  await page.getByTestId('undo').click();
  await page.waitForTimeout(120);
}
check('join demo walls undone for clean slate', (await elementCount()) === beforeJoins);

// --- 3. Reference point and plane tools ------------------------------------
console.log('\n[3] reference points and planes');
const refCount = () => page.locator('[data-kind="reference"]').count();
await useTool('Point');
await clickCanvas(0.45, 0.55);
check('ref point created', (await refCount()) >= 1);
check('ref point auto-selected after place', await isNamedItemSelected('reference', 'Ref point'));
await useTool('Plane');
await clickCanvas(0.5, 0.45);
await clickCanvas(0.62, 0.45);
check('ref plane created', (await refCount()) >= 2);
check('ref plane auto-selected after place', await isNamedItemSelected('reference', 'Ref plane'));
await page.getByTestId('browser-search').fill('ref');
await page.waitForTimeout(80);
check('search lists refs', (await refCount()) >= 2);
check('search hides walls', (await page.locator('[data-kind="instance"]').count()) === 0);
await page.getByTestId('browser-search').press('Escape');
await page.waitForTimeout(80);
check('Esc clears search', (await page.getByTestId('browser-search').inputValue()) === '');

console.log('\n[3a] viewport pick for references');
await useTool('Select');
await clickCanvas(0.12, 0.15);
check(
  'references deselected on empty click',
  (await page.locator('[data-kind="reference"].selected').count()) === 0,
);
await clickCanvas(0.55, 0.45);
check('ref plane selected via viewport click', await isNamedItemSelected('reference', 'Ref plane'));
await clickCanvas(0.12, 0.15);
await clickCanvas(0.45, 0.55);
check('ref point selected via viewport click', await isNamedItemSelected('reference', 'Ref point'));

// --- 3b. Grid axis (two-click placement + inspector params) ----------------
console.log('\n[3b] grid axes');
const gridCount = () => page.locator('[data-kind="grid_axis"]').count();
await useTool('Grid');
await clickCanvas(0.4, 0.62);
await clickCanvas(0.7, 0.62);
check('grid axis created', (await gridCount()) >= 1);
check('grid axis auto-selected after place', await isTreeItemSelected('grid_axis', 0));
const labelField = page.locator('[data-section="instance"] input[type="text"]').first();
await labelField.fill('A');
await labelField.press('Enter');
await page.waitForTimeout(200);
check(
  'grid label editable in inspector after auto-select',
  (await page.locator('.grid-axis-label').filter({ hasText: 'A' }).count()) >= 1,
);
await page.getByTestId('browser-tab-model').click();
check('model tab lists grid axes', (await gridCount()) >= 1);

console.log('\n[3c] viewport pick for grid axis');
await useTool('Select');
await clickCanvas(0.12, 0.15);
check('grid axis deselected on empty click', !(await isTreeItemSelected('grid_axis', 0)));
await clickCanvas(0.55, 0.62);
check('grid axis selected via viewport click', await isTreeItemSelected('grid_axis', 0));
check(
  'grid inspector visible after viewport pick',
  (await page.locator('[data-section="instance"] input[type="text"]').first().inputValue()) === 'A',
);
await page.locator('[data-kind="grid_axis"]').first().click();
await page.waitForTimeout(200);
await labelField.fill('B');
await labelField.press('Enter');
await page.waitForTimeout(200);
check(
  'grid label editable in inspector from browser',
  (await page.locator('.grid-axis-label').filter({ hasText: 'B' }).count()) >= 1,
);

// --- 3d. Level / construction line / section cut (Basics phase 1) ----------
console.log('\n[3d] Basics: Level, construction line, section cut');
await page.getByTestId('browser-tab-views').click();
const levelCountBefore = await page.locator('.level-list li').count();
check('levels shown once', (await page.locator('.level-list').count()) === 1);
await useTool('Level');
await clickCanvas(0.5, 0.5);
const levelCountAfter = await page.locator('.level-list li').count();
await page.getByTestId('browser-tab-model').click();
check('Level tool adds a storey', levelCountAfter === levelCountBefore + 1, `was ${levelCountBefore} now ${levelCountAfter}`);

const clineCount = () => page.locator('[data-kind="construction_line"]').count();
await useTool('Construction line');
await clickCanvas(0.35, 0.58);
await clickCanvas(0.65, 0.58);
check('construction line created', (await clineCount()) >= 1);
check('construction line auto-selected', await isTreeItemSelected('construction_line', 0));

const cutCount = () => page.locator('[data-kind="section_cut"]').count();
await useTool('Section');
await clickCanvas(0.42, 0.48);
await clickCanvas(0.68, 0.48);
check('section cut created', (await cutCount()) >= 1);
check('section cut auto-selected', await isTreeItemSelected('section_cut', 0));

console.log('\n[3d2] Properties clears when switching create tools');
await openType('area');
await page.waitForTimeout(80);
await useTool('By walls');
await page.waitForTimeout(200);
check(
  'section cut deselected in browser after tool change',
  !(await isTreeItemSelected('section_cut', 0)),
);
const inspectorAfterDetect = await page.locator('.inspector-body, .panel-right .empty').first().textContent();
check(
  'Properties not showing stale section cut inspector',
  !inspectorAfterDetect?.includes('This section'),
  inspectorAfterDetect?.slice(0, 120) ?? '',
);
await page.screenshot({ path: `${OUT}/apex-inspector-clears-on-tool-change.png`, fullPage: true });

check('model tab lists lines/cuts', (await clineCount()) + (await cutCount()) >= 2);

// --- 3e. Spaces: closed polyline space (Area type) --------------------------
console.log('\n[3e] Spaces: place closed space');
await openType('area');
await page.waitForTimeout(80);
const spacesTools = await flyoutLabels();
console.log('  spaces toolbar:', spacesTools.join(' | '));
check('"Space" on Spaces tab', spacesTools.includes('Space'));
check('"By walls" on Spaces tab', spacesTools.includes('By walls'));
const spaceCount = () => page.locator('[data-kind="space"]').count();
await useTool('Space');
await clickCanvas(0.30, 0.40);
await clickCanvas(0.48, 0.40);
await clickCanvas(0.48, 0.55);
await clickCanvas(0.30, 0.55);
await canvas.dblclick({ position: { x: box.width * 0.30, y: box.height * 0.55 } });
await page.waitForTimeout(400);
check('space created', (await spaceCount()) >= 1);
check('space auto-selected', await isTreeItemSelected('space', 0));
const spaceLabelField = page.locator('[data-section="instance"] input[type="text"]').first();
await spaceLabelField.fill('Kitchen');
await spaceLabelField.press('Enter');
await page.waitForTimeout(200);
check(
  'space label editable in inspector',
  (await page.locator('.space-label').filter({ hasText: 'Kitchen' }).count()) >= 1,
);
await page.screenshot({ path: `${OUT}/apex-spaces-placed.png`, fullPage: true });

// Detect rooms from the four walls placed in [2]; keep the manual Kitchen space.
console.log('\n[3e2] Detect rooms from wall loops');
const spacesBeforeDetect = await spaceCount();
await useTool('By walls');
await clickCanvas(0.5, 0.5);
await page.waitForTimeout(400);
const spacesAfterDetect = await spaceCount();
check(
  'detect rooms created ≥1 auto space',
  spacesAfterDetect > spacesBeforeDetect,
  `before ${spacesBeforeDetect} after ${spacesAfterDetect}`,
);
check(
  'manual Kitchen space preserved',
  (await page.locator('.space-label').filter({ hasText: 'Kitchen' }).count()) >= 1,
);
check('space overlay labels visible after detect', (await page.locator('.space-label').count()) >= 2);
await page.screenshot({ path: `${OUT}/apex-detect-rooms.png`, fullPage: true });

// --- 4. Point, two-point and three-point gestures all work -----------------
console.log('\n[4] every other built-in gesture');
await useTool('Column');
await clickCanvas(0.32, 0.5);
check('column placed with one pick', (await elementCount()) === 5);

await useTool('Beam');
await clickCanvas(0.32, 0.5);
await clickCanvas(0.58, 0.5);
check('beam placed with two picks', (await elementCount()) === 6);

await useTool('Wall');
await page.getByRole('button', { name: 'Arc', exact: true }).click();
await clickCanvas(0.66, 0.5);
await clickCanvas(0.74, 0.58);
await clickCanvas(0.66, 0.66);
check('arc wall placed on the same Wall tool', (await elementCount()) === 7);
check(
  'arc is still a Wall, not a second type',
  (await page.locator('[data-kind="instance"]').filter({ hasText: /^Wall \d+/ }).count()) === 5,
);

await useTool('Wall');
await page.getByRole('button', { name: 'Polyline', exact: true }).click();
await clickCanvas(0.28, 0.42);
await clickCanvas(0.40, 0.42);
await clickCanvas(0.40, 0.52);
await canvas.dblclick({ position: { x: box.width * 0.28, y: box.height * 0.52 } });
await page.waitForTimeout(300);
check('polyline wall placed on the same Wall tool', (await elementCount()) === 8);

await useTool('Slab');
await clickCanvas(0.34, 0.54);
await clickCanvas(0.56, 0.54);
await clickCanvas(0.56, 0.66);
await clickCanvas(0.34, 0.66);
await canvas.dblclick({ position: { x: box.width * 0.34, y: box.height * 0.66 } });
await page.waitForTimeout(300);
check('slab placed with polyline gesture', (await elementCount()) === 9);

await useTool('Select');
await page.locator('[data-kind="instance"]').filter({ hasText: /^Slab \d+/ }).first().click();
await page.waitForTimeout(300);
const slabLabels = await page
  .locator('.inspector-body .field label')
  .evaluateAll((els) => els.map((e) => e.textContent.trim()));
check('slab thickness field rendered', slabLabels.some((l) => l.startsWith('Thickness')));
await page.locator('[data-kind="instance"]').filter({ hasText: /^Wall \d+/ }).first().click();
await page.waitForTimeout(300);
check('inspector heading shows genus › species', /›/.test((await page.getByTestId('inspector-lineage').textContent()) ?? ''));
check('inspector Identity section collapsed by default', (await page.locator('.inspector-group.is-closed[data-group="identity"]').count()) === 1);
check('no attach buttons duplicated in inspector', (await page.locator('.inspector button', { hasText: /attach|привяз/i }).count()) === 0);
await page.locator('[data-kind="instance"]').filter({ hasText: /^Slab \d+/ }).first().click();
await page.waitForTimeout(300);
const slabThickness = page.locator('[data-section="instance"] input[type="number"]').first();
await slabThickness.fill('0.35');
await slabThickness.press('Enter');
await page.waitForTimeout(400);
check('slab thickness edit applied', Number(await slabThickness.inputValue()) === 0.35);
await slabThickness.focus();
await clickCanvas(0.05, 0.05);
await page.waitForTimeout(300);
check('canvas click commits/blurs a focused property field', await page.evaluate(() => !(document.activeElement instanceof HTMLInputElement)));

await page.screenshot({ path: `${OUT}/apex-02-all-components.png`, fullPage: true });

// --- 4c. Move and Copy transform tools ------------------------------------
console.log('\n[4c] move and copy transforms');

async function firstColumnState() {
  return page.evaluate(async () => {
    const mod = await import('/src/wasm/apex.ts');
    const col = mod.apexListElements().find((e) => e.component_id === 'apex.column');
    if (!col) return null;
    return {
      id: col.id,
      anchor: col.anchors?.[0] ?? null,
      parent_id: col.parent_id ?? null,
    };
  });
}

async function columnIds() {
  return page.evaluate(async () => {
    const mod = await import('/src/wasm/apex.ts');
    return mod
      .apexListElements()
      .filter((e) => e.component_id === 'apex.column')
      .map((e) => e.id)
      .sort();
  });
}

const countBeforeMove = await elementCount();
await useTool('Select');
await page.locator('[data-kind="instance"]').filter({ hasText: /^Column \d+/ }).first().click();
await page.waitForTimeout(200);
const beforeMove = await firstColumnState();
check('column selected for move', !!beforeMove?.anchor);

await useTool('Move');
await clickCanvas(0.42, 0.6);
// Ghost-only preview: pointer move must not change document anchors.
await page.mouse.move(box.x + box.width * 0.48, box.y + box.height * 0.6);
await page.waitForTimeout(80);
const midPreview = await firstColumnState();
check(
  'move preview leaves document position unchanged',
  !!midPreview &&
    midPreview.id === beforeMove.id &&
    Math.hypot(
      (midPreview.anchor?.[0] ?? 0) - (beforeMove.anchor?.[0] ?? 0),
      (midPreview.anchor?.[2] ?? 0) - (beforeMove.anchor?.[2] ?? 0),
    ) < 1e-6,
  `preview mutated anchors before=${JSON.stringify(beforeMove?.anchor)} mid=${JSON.stringify(midPreview?.anchor)}`,
);
await clickCanvas(0.52, 0.6);
await page.waitForTimeout(300);
check('move keeps element count', (await elementCount()) === countBeforeMove);
const afterMove = await firstColumnState();
const movedDx = Math.abs((afterMove?.anchor?.[0] ?? 0) - (beforeMove?.anchor?.[0] ?? 0));
const movedDz = Math.abs((afterMove?.anchor?.[2] ?? 0) - (beforeMove?.anchor?.[2] ?? 0));
check(
  'move changes column position',
  !!afterMove && afterMove.id === beforeMove.id && (movedDx > 0.05 || movedDz > 0.05),
  `before=${JSON.stringify(beforeMove?.anchor)} after=${JSON.stringify(afterMove?.anchor)}`,
);
await page.getByTestId('undo').click();
await page.waitForTimeout(300);
check('undo reverts move', (await elementCount()) === countBeforeMove);
const afterUndoMove = await firstColumnState();
check(
  'undo restores column position',
  !!afterUndoMove &&
    afterUndoMove.id === beforeMove.id &&
    Math.hypot(
      (afterUndoMove.anchor?.[0] ?? 0) - (beforeMove.anchor?.[0] ?? 0),
      (afterUndoMove.anchor?.[2] ?? 0) - (beforeMove.anchor?.[2] ?? 0),
    ) < 0.05,
  `restored=${JSON.stringify(afterUndoMove?.anchor)}`,
);

const idsBeforeCopy = await columnIds();
await useTool('Select');
await page.locator('[data-kind="instance"]').filter({ hasText: /^Column \d+/ }).first().click();
await page.waitForTimeout(120);
await useTool('Copy');
await clickCanvas(0.42, 0.6);
await clickCanvas(0.48, 0.66);
await page.waitForTimeout(300);
const idsAfterCopy = await columnIds();
check('copy adds one column', idsAfterCopy.length === idsBeforeCopy.length + 1);
const copiedId = idsAfterCopy.find((id) => !idsBeforeCopy.includes(id));
check('copy introduced a new column id', !!copiedId);
check('undo enabled after copy', await page.getByTestId('undo').isEnabled());
await page.getByTestId('undo').click();
await page.waitForTimeout(300);
const idsAfterUndoCopy = await columnIds();
check(
  'undo removes the copied column',
  idsAfterUndoCopy.length === idsBeforeCopy.length &&
    !idsAfterUndoCopy.includes(copiedId) &&
    idsAfterUndoCopy.join(',') === idsBeforeCopy.join(','),
  `before=${idsBeforeCopy} afterUndo=${idsAfterUndoCopy} copied=${copiedId}`,
);

await page.keyboard.press('m');
await page.waitForTimeout(120);
check(
  'M hotkey activates Move',
  ((await page.getByTestId('context-bar').textContent()) ?? '').includes('Move'),
);
await page.keyboard.press('Escape');
await page.waitForTimeout(120);

// --- 4. Schema-driven inspector -------------------------------------------
console.log('\n[5] inspector generated from the parameter schema');
await useTool('Select');
await page.getByTestId('browser-tab-model').click();
// Elements are listed by id, so pick the wall by name rather than by position.
const wallRow = page.locator('[data-kind="instance"]').filter({ hasText: /^Wall \d+/ }).first();
await wallRow.scrollIntoViewIfNeeded();
await wallRow.click();
await page.waitForTimeout(300);

const labels = await page
  .locator('.inspector-body .field label')
  .evaluateAll((els) => els.map((e) => e.textContent.trim()));
console.log('  fields:', labels.join(' | '));
check('height field rendered from the schema', labels.some((l) => l.startsWith('Height')));
check('thickness field rendered from the schema', labels.some((l) => l.startsWith('Thickness')));
check('wall profile control is present', labels.some((l) => l.startsWith('Species')));
check('instance block is present', (await page.locator('[data-section="instance"]').count()) === 1);
check('type block is present', (await page.locator('[data-section="type"]').count()) === 1);
check(
  'wall thickness override field is present',
  (await page.getByTestId('wall-thickness-field').count()) >= 1,
);

const wallProfile = page.locator('.inspector-body select').first();
check('default wall profile is rectangle', (await wallProfile.inputValue()) === 'apex.wall.rect');
await wallProfile.selectOption('apex.wall.round');
await page.waitForTimeout(400);
check(
  'wall profile switched to round without a second tool',
  (await wallProfile.inputValue()) === 'apex.wall.round',
);
await wallProfile.selectOption('apex.wall.rect');
await page.waitForTimeout(200);

const heightInput = page.locator('[data-section="instance"] input[type="number"]').first();
await heightInput.fill('5.0');
await heightInput.press('Enter');
await page.waitForTimeout(400);
const heightAfter = await heightInput.inputValue();
check('height edit applied', Number(heightAfter) === 5, `input reads ${heightAfter}`);
await page.screenshot({ path: `${OUT}/apex-03-inspector-edit.png`, fullPage: true });

// --- 4b. Undo / redo -------------------------------------------------------
console.log('\n[4b] document undo and redo');
check('undo is enabled after edits', await page.getByTestId('undo').isEnabled());
await page.getByTestId('undo').click();
await page.waitForTimeout(400);
let heightAfterUndo = Number(await heightInput.inputValue());
if (heightAfterUndo === 5) {
  // Blur/Enter can record two identical param commits; step back once more.
  await page.getByTestId('undo').click();
  await page.waitForTimeout(400);
  heightAfterUndo = Number(await heightInput.inputValue());
}
check('undo reverts height edit', heightAfterUndo !== 5);
await page.getByTestId('redo').click();
await page.waitForTimeout(400);
check('redo restores height edit', Number(await heightInput.inputValue()) === 5);

const countBeforeColumn = await elementCount();
await useTool('Column');
await clickCanvas(0.42, 0.6);
check('column placed for undo', (await elementCount()) === countBeforeColumn + 1);
await page.getByTestId('undo').click();
await page.waitForTimeout(300);
check('undo removes placed column', (await elementCount()) === countBeforeColumn);
await page.keyboard.press('Control+Shift+Z');
await page.waitForTimeout(300);
check('redo hotkey restores column', (await elementCount()) === countBeforeColumn + 1);
await page.getByTestId('undo').click();
await page.waitForTimeout(300);
check('cleanup leaves element count unchanged', (await elementCount()) === countBeforeColumn);

// --- 5. Column profile is a parameter, not a second tool -------------------
console.log('\n[6] column profile switches on the same tool');
await page.locator('[data-kind="instance"]').filter({ hasText: /^Column \d+/ }).first().click();
await page.waitForTimeout(300);
const profileSelect = page.locator('.inspector-body select').first();
check('profile control is present', (await profileSelect.count()) === 1);
const profileBefore = await profileSelect.inputValue();
check('default column profile is rectangle', profileBefore === 'apex.rect');
await profileSelect.selectOption('apex.round');
await page.waitForTimeout(400);
const profileAfter = await profileSelect.inputValue();
check('profile switched to round without a second tool', profileAfter === 'apex.round', `got ${profileAfter}`);
check('still a single column element', (await elementCount()) === 9);
await page.screenshot({ path: `${OUT}/apex-05-column-profile.png`, fullPage: true });

// --- 6. A user component installed at runtime ------------------------------
console.log('\n[7] user component installed through the module SDK');
const sdkError = await page.evaluate(() => {
  try {
    window.apex.defineComponent({
      id: 'acme.planter',
      display_name: 'Planter',
      category: 'furniture',
      source: 'visual',
      placement: 'point',
      descriptor: { purpose: 'A round planter placed at one point.', units: 'metres' },
      params: [
        { id: 'radius', label: 'Radius', kind: 'length', default: 0.5 },
        { id: 'height', label: 'Height', kind: 'length', default: 0.9 },
      ],
      recipe: {
        op: 'extrude',
        profile: { shape: 'circle', radius: { op: 'param', id: 'radius' }, segments: 24 },
        height: { op: 'param', id: 'height' },
      },
    });
    return null;
  } catch (e) {
    return String(e);
  }
});
check('defineComponent accepted', sdkError === null, sdkError ?? '');

await page.waitForTimeout(400);
const toolsAfter = await panelNames();
check('bench is the one furniture button', toolsAfter.includes('Bench') && !toolsAfter.includes('Furniture'));
check('planter genus is not its own button', !toolsAfter.includes('Planter'));

await useTool('Bench');
await page.getByTestId('category-type-button').click();
await page.getByTestId('category-type-genus-acme.planter').click();
await clickCanvas(0.45, 0.58);
const afterPlanter = await elementCount();
check('user component placed like a built-in', afterPlanter === 10, `got ${afterPlanter}`);

await useTool('Select');
await page.locator('[data-kind="instance"]', { hasText: 'Planter' }).first().click();
await page.waitForTimeout(300);
const planterLabels = await page
  .locator('.inspector-body .field label')
  .evaluateAll((els) => els.map((e) => e.textContent.trim()));
console.log('  planter fields:', planterLabels.join(' | '));
check(
  'its inspector is built from its own schema',
  planterLabels.some((l) => l.startsWith('Radius')),
);

// A definition the core should refuse: the recipe uses an undeclared param.
const rejected = await page.evaluate(() => {
  try {
    window.apex.defineComponent({
      id: 'acme.broken',
      display_name: 'Broken',
      category: 'test',
      placement: 'point',
      params: [],
      recipe: {
        op: 'extrude',
        profile: { shape: 'circle', radius: { op: 'const', value: 0.5 } },
        height: { op: 'param', id: 'nope' },
      },
    });
    return null;
  } catch (e) {
    return String(e);
  }
});
check('an invalid definition is refused at registration', rejected !== null, 'it was accepted');
check(
  'no tool was added for the rejected component',
  !(await panelNames()).includes('Broken'),
);

// Descriptors are mandatory for components and tools.
const undescribed = await page.evaluate(() => {
  const out = {};
  try {
    window.apex.defineComponent({
      id: 'acme.nodesc',
      display_name: 'No descriptor',
      category: 'test',
      placement: 'point',
      params: [],
      recipe: { op: 'extrude', profile: { shape: 'circle', radius: { op: 'const', value: 0.5 } }, height: { op: 'const', value: 1 } },
    });
    out.component = null;
  } catch (e) {
    out.component = String(e);
  }
  try {
    window.apex.registerTool({ id: 'acme.nodesc-tool', label: 'NoDesc', hint: () => '' });
    out.tool = null;
  } catch (e) {
    out.tool = String(e);
  }
  return out;
});
check('a component without a descriptor is refused', /descriptor/.test(undescribed.component ?? ''), String(undescribed.component));
check('a tool without a descriptor is refused', /descriptor/.test(undescribed.tool ?? ''), String(undescribed.tool));

await page.screenshot({ path: `${OUT}/apex-04-user-component.png`, fullPage: true });

// --- 7. Shared type vs this element, sketch editor on an existing profile --
console.log('\n[8] sketch editor edits a shared type dimension');
await useTool('Select');
const wallItems = page.locator('[data-kind="instance"]').filter({ hasText: /^Wall \d+/ });
await wallItems.first().click();
await page.waitForTimeout(200);
await page.getByTestId('edit-type').click();
await page.waitForSelector('[data-testid="profile-editor"]');
check(
  'sketch canvas is the editor',
  (await page.locator('[data-testid="profile-sketch"]').count()) === 1,
);
const typeDefault = page.locator('[data-testid="param-default-thickness"]');
check('inferred thickness dimension is present', (await typeDefault.count()) === 1);
await typeDefault.fill('0.45');
await page.getByTestId('save-profile').click();
await page.waitForTimeout(400);
check(
  'editor closed after save',
  (await page.locator('[data-testid="profile-editor"]').count()) === 0,
);
const thicknessAfterType = await page
  .locator('[data-section="type"] input[type="number"]')
  .first()
  .inputValue();
check(
  'type thickness updated on the selected wall',
  Number(thicknessAfterType) === 0.45,
  `got ${thicknessAfterType}`,
);
await wallItems.nth(1).click();
await page.waitForTimeout(200);
const thicknessOnOther = await page
  .locator('[data-section="type"] input[type="number"]')
  .first()
  .inputValue();
check(
  'the same profile type changed the other wall too',
  Number(thicknessOnOther) === 0.45,
  `got ${thicknessOnOther}`,
);

// --- 8. Draw a new profile with the mouse ---------------------------------
console.log('\n[9] mouse-drawn profile');
await useTool('Wall');
await page.getByTestId('new-profile').click();
await page.waitForSelector('[data-testid="profile-sketch"]');
const sketch = page.locator('[data-testid="profile-sketch"]');
const sketchBox = await sketch.boundingBox();
if (!sketchBox) throw new Error('no sketch canvas');
async function clickSketch(nx, ny) {
  await page.mouse.click(sketchBox.x + sketchBox.width * nx, sketchBox.y + sketchBox.height * ny);
  await page.waitForTimeout(140);
}
await clickSketch(0.32, 0.68);
await clickSketch(0.68, 0.68);
await clickSketch(0.68, 0.32);
await clickSketch(0.32, 0.32);
await page.getByTestId('close-outline').click();
await page.waitForTimeout(200);
await page.getByTestId('dimension-all').click();
await page.waitForTimeout(200);
await clickSketch(0.5, 0.68);
await page.waitForTimeout(200);
await page.getByTestId('constraint-horizontal').click();
await page.waitForTimeout(200);
check(
  'horizontal constraint badge on top edge',
  (await page.locator('[data-testid="constraint-badge-0"]').count()) === 1,
);
await page.getByTestId('constraint-equal-length').click();
await page.waitForTimeout(200);
check(
  'equal length links parallel edges',
  (await page.locator('[data-testid="constraint-badge-2"]').count()) === 1,
);
const idField = page.locator('[data-testid="profile-editor"] input[type="text"]').first();
await idField.fill('user.wall.smoke');
const nameField = page.locator('[data-testid="profile-editor"] input[type="text"]').nth(1);
await nameField.fill('Smoke rect');
await page.getByTestId('save-profile').click();
await page.waitForTimeout(400);
check(
  'drawn profile editor closed',
  (await page.locator('[data-testid="profile-editor"]').count()) === 0,
);
const placementProfiles = await page
  .locator('[data-section="instance"] select')
  .first()
  .locator('option')
  .evaluateAll((els) => els.map((e) => e.value));
check(
  'new profile appears in the wall list',
  placementProfiles.includes('user.wall.smoke'),
  `options: ${placementProfiles.join(', ')}`,
);
const toolHeight = page.locator('[data-section="instance"] input[type="number"]').first();
if ((await toolHeight.count()) > 0) {
  await toolHeight.fill('4.2');
  check(
    'instance height is editable on the Wall tool',
    Number(await toolHeight.inputValue()) === 4.2,
    `got ${await toolHeight.inputValue()}`,
  );
} else {
  check('instance height is editable on the Wall tool', false, 'no instance number field');
}
await page.screenshot({ path: `${OUT}/apex-06-profile-editor.png`, fullPage: true });

// --- New genus (the modal component editor is retired) ---------------------
console.log('\n[10] new genus instead of the modal component editor');
await page.getByTestId('browser-tab-genera').click();
check('my library is in the genera browser', (await page.getByTestId('genus-library').count()) === 1);
check('old component editor entry is gone', (await page.getByTestId('browser-genus-legacy').count()) === 0);
await page.getByTestId('browser-new-component').click();
await page.waitForSelector('[data-testid="genus-editor"]');
check('new genus opens in the genus editor', (await page.getByTestId('genus-name').count()) === 1);
check('modal component editor is gone', (await page.locator('[data-testid="component-editor"]').count()) === 0);
await page.getByTestId('genus-name').fill('Smoke box');
await page.getByTestId('genus-id').fill('user.smoke.box');
  await page.getByTestId('genus-cell-height-default').fill('1500');
await page.getByTestId('genus-save').click();
await page.waitForFunction(() => !document.querySelector('[data-testid="genus-dirty"]'));
await page.getByTestId('genus-exit').click();
await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
check('Smoke box tool on toolbar', await toolbarHasTool('Custom'));
check('smoke box genus is not its own button', !(await panelNames()).includes('Smoke box'));
await page.getByTestId('browser-tab-model').click();
const beforeSmokeBox = await elementCount();
await useTool('Custom');
await clickCanvas(0.52, 0.52);
const afterSmokeBox = await elementCount();
check('new genus placed', afterSmokeBox > beforeSmokeBox, `count ${afterSmokeBox}`);
await useTool('Select');
await page.locator('[data-kind="instance"]', { hasText: 'Smoke box' }).first().click();
await page.waitForFunction(() => document.querySelector('[data-section="instance"] input[type="number"]'));
const smokeHeight = page.locator('[data-section="instance"] input[type="number"]').first();
await smokeHeight.fill('2');
await smokeHeight.blur();
check('instance param edited on placed smoke box', Number(await smokeHeight.inputValue()) === 2);
await page.getByTestId('browser-tab-genera').click();
await page.locator('[data-kind="component_def"]', { hasText: 'Smoke box' }).click();
await page.getByTestId('browser-genus-edit').click();
await page.waitForSelector('[data-testid="genus-editor"]');
check('user genus opens in the genus editor', (await page.getByTestId('genus-editor').count()) === 1);
await page.getByTestId('genus-exit').click();
await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
await page.screenshot({ path: `${OUT}/apex-08-component-editor.png`, fullPage: true });

// A derived window genus stays under the Window button.
console.log('\n[10b] derived window genus does not grow the panel');
await page.getByTestId('browser-tab-genera').click();
await openType('point');
await page.waitForTimeout(80);
const pointButtons = () => page.locator('[data-testid="tool-flyout"][data-type="point"] [data-testid^="tool-"]').count();
const ribbonBeforeDerive = await pointButtons();
await page.locator('[data-kind="component_def"][data-id="apex.window"]').click();
await page.getByTestId('browser-genus-derive').click();
await page.waitForSelector('[data-testid="genus-editor"]');
check(
  'derived window name is localized',
  (await page.getByTestId('genus-name').inputValue()) === 'Window (copy)',
  await page.getByTestId('genus-name').inputValue(),
);
await page.getByTestId('genus-save').click();
await page.waitForFunction(() => !document.querySelector('[data-testid="genus-dirty"]'));
await page.getByTestId('genus-exit').click();
await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
await openType('point');
await page.waitForTimeout(80);
const ribbonAfterDerive = await pointButtons();
check(
  'derived window does not add a panel button',
  ribbonBeforeDerive === ribbonAfterDerive,
  `${ribbonBeforeDerive} -> ${ribbonAfterDerive}`,
);
check('no Window (copy) button', !(await flyoutLabels()).includes('Window (copy)'));
await useTool('Window');
await page.getByTestId('category-type-button').click();
await page.waitForSelector('[data-testid="category-type-panel"]');
const derivedGenus = page.getByTestId('category-type-genus-user.window');
check('derived genus is selectable under Window', (await derivedGenus.count()) === 1);
const derivedTip = (await derivedGenus.getAttribute('title')) ?? '';
check(
  'derived genus tooltip is a description',
  derivedTip.length > 0 && derivedTip !== 'Window (copy)',
  derivedTip,
);
await page.keyboard.press('Escape');
await useTool('Select');

// --- 9. Project browser grouping and save/load ----------------------------
console.log('\n[11] project browser and persistence');
check(
  'browser is present',
  (await page.locator('[data-testid="project-browser"]').count()) >= 1,
);
await page.getByTestId('browser-tab-genera').click();
const typeCount = await page.locator('[data-kind="type"]').count();
check('type browser lists profiles', typeCount >= 5, `got ${typeCount}`);
await page.getByTestId('browser-tab-model').click();
const instCount = await page.locator('[data-kind="instance"]').count();
check('instance browser lists elements', instCount >= 8, `got ${instCount}`);
await page.keyboard.press('Control+b');
await page.waitForTimeout(80);
check('Ctrl+B collapses browser', (await page.getByTestId('sidebar-expand').count()) === 1);
check(
  'collapse state persisted',
  await page.evaluate(() => JSON.parse(localStorage.getItem('apex.sidebar') || '{}').collapsed === true),
);
await page.getByTestId('sidebar-expand').click();
await page.waitForSelector('[data-testid="project-browser"]');
check('tab persists', (await page.getByTestId('browser-tab-model').getAttribute('aria-selected')) === 'true');
await page.getByTestId('browser-arrange-toggle').click();
await page.getByTestId('browser-group').selectOption('category');
check(
  'grouping by category still lists instances',
  (await page.locator('[data-kind="instance"]').count()) === instCount,
);

const beforeReload = await elementCount();
check('File menu is present', (await page.getByTestId('file-menu').count()) === 1);
await page.getByTestId('settings-menu-summary').click();
await page.waitForSelector('[data-testid="settings-dialog"]');
check('Settings (⚙) modal holds kernel + agent', (await page.locator('[data-testid="settings-dialog"] [data-testid="kernel-toggle"]').count()) === 1 && (await page.locator('[data-testid="settings-dialog"] [data-testid="agent-bridge"]').count()) === 1);
await page.getByTestId('settings-dialog-close').click();
await page.waitForSelector('[data-testid="settings-dialog"]', { state: 'detached' });
check('IFC export lives in File menu', (await page.locator('[data-testid="file-menu"] [data-testid="export-apex.ifc"]').count()) === 1);
check('View pill present', (await page.getByTestId('view-controls').count()) === 1);
await page.locator('[data-testid="file-menu"]').evaluate((el) => {
  el.open = true;
});
await page.getByTestId('save-project').click();
await page.waitForTimeout(200);
await page.reload({ waitUntil: 'networkidle' });
await page.waitForSelector('canvas');
await page.waitForTimeout(1500);
const afterReload = await elementCount();
check(
  'project survived reload',
  afterReload === beforeReload,
  `before ${beforeReload} after ${afterReload}`,
);
check('user component tool survived reload', await toolbarHasTool('Custom'));
await page.screenshot({ path: `${OUT}/apex-07-browser-save.png`, fullPage: true });

// --- Parent / Detach (after undo-sensitive sections so history stays clean) ---
// Toolbar buttons are asserted in [1]. Folded here from the old orphan
// apps/web/parent-e2e.cjs (removed).
console.log('\n[parent] parent and detach');
const parentRoundTrip = await page.evaluate(async () => {
  const mod = await import('/src/wasm/apex.ts');
  const els = mod.apexListElements();
  const wall = els.find((e) => e.component_id === 'apex.wall');
  const col = els.find((e) => e.component_id === 'apex.column');
  if (!wall || !col) return { ok: false, reason: 'missing wall or column' };
  mod.apexSetElementParent(col.id, wall.id);
  const attached = mod.apexListElements().find((e) => e.id === col.id)?.parent_id ?? null;
  mod.apexSetElementParent(col.id, null);
  const detached = mod.apexListElements().find((e) => e.id === col.id)?.parent_id ?? null;
  return {
    ok: true,
    attached: attached === wall.id,
    detached: detached === null,
  };
});
check(
  'parent attaches column to wall',
  parentRoundTrip.ok && parentRoundTrip.attached,
  parentRoundTrip.reason || '',
);
check('detach clears parent_id', parentRoundTrip.ok && parentRoundTrip.detached);
await useTool('No parent');
check(
  'No parent tool activates',
  ((await page.getByTestId('context-bar').textContent()) ?? '').includes('No parent'),
);

const badge = await page.getByTestId('statusbar').textContent();
console.log('\nbadge:', badge);

// --- Sample house load (replaces the in-progress smoke document) ------------
console.log('\n[sample] Load modern house sample');
const houseCounts = await page.evaluate(() => {
  const ok = window.__apexTest?.loadSampleProject?.() === true;
  const scene = window.__apexTest?.api?.getScene?.();
  const els = scene?.elements ?? [];
  const by = {};
  for (const e of els) by[e.component_id] = (by[e.component_id] ?? 0) + 1;
  const spaces = scene?.spaces ?? [];
  const levels = scene?.levels ?? [];
  return {
    ok,
    walls: by['apex.wall'] ?? 0,
    columns: by['apex.column'] ?? 0,
    roofs: by['apex.roof'] ?? 0,
    stairs: by['apex.stair'] ?? 0,
    slabs: by['apex.slab'] ?? 0,
    fences: by['apex.site_line'] ?? 0,
    gates: by['apex.gate'] ?? 0,
    surfaces: by['apex.site_surface'] ?? 0,
    terrains: by['apex.terrain'] ?? 0,
    spaces: spaces.length,
    levels: Array.isArray(levels) ? levels.length : Object.keys(levels).length,
  };
});
const houseOk = houseCounts?.ok === true;
check('sample house loaded via __apexTest', houseOk);
console.log('  house:', JSON.stringify(houseCounts));
check('sample has flat roofs', (houseCounts?.roofs ?? 0) >= 2);
check('sample has cantilever columns', (houseCounts?.columns ?? 0) >= 3);
check('sample has stair', (houseCounts?.stairs ?? 0) >= 1);
check('sample has 3 levels', (houseCounts?.levels ?? 0) >= 3);
check('sample has the room program', (houseCounts?.spaces ?? 0) >= 13);
check('sample has many walls', (houseCounts?.walls ?? 0) >= 20);
check('sample has fence loop', (houseCounts?.fences ?? 0) >= 6);
check('sample has gate', (houseCounts?.gates ?? 0) >= 1);
check('sample has site surfaces', (houseCounts?.surfaces ?? 0) >= 3);
check('sample has terrain', (houseCounts?.terrains ?? 0) >= 1);
await page.screenshot({ path: `${OUT}/apex-sample-house.png`, fullPage: true });


// --- Genus editor mode (same window; the project state survives) ----------
console.log('\n[13] genus editor mode');
{
  const camera = () =>
    page.evaluate(() => JSON.stringify(document.querySelector('[data-testid="viewport-canvas"]')?.__apexRenderer?.getCamera() ?? null));
  await page.getByTestId('browser-tab-model').click();
  await page.locator('[data-kind="instance"]').filter({ hasText: /^Wall/ }).first().click();
  await page.waitForTimeout(200);
  const before = {
    cam: await camera(),
    selected: await page.locator('[data-kind="instance"].selected').count(),
    undo: await page.getByTestId('undo').isDisabled(),
    elements: await elementCount(),
  };
  await page.getByTestId('browser-tab-genera').click();
  const winRow = page.locator('[data-kind="component_def"][data-id="apex.window"]');
  check('built-in window listed in Роды', (await winRow.count()) === 1);
  await winRow.click();
  await page.getByTestId('browser-genus-derive').click();
  await page.waitForSelector('[data-testid="genus-editor"]');
  await page.waitForTimeout(800);
  check('genus editor opens in the same window', (await page.getByTestId('genus-mode-badge').count()) === 1);
  check('new genus is marked unsaved', (await page.getByTestId('genus-dirty').count()) === 1);
  check(
    'genus views show the window',
    (await page.locator('[data-testid="genus-view-front"] [data-item="frame"]').count()) >= 1 &&
      (await page.locator('[data-testid="genus-view-plan"] [data-item="infill"]').count()) >= 1 &&
      (await page.getByTestId('genus-host').count()) >= 1,
  );
  check('structure lists inherited window items', (await page.getByTestId('genus-tree-opening').count()) === 1);
  check('build time in the status bar', /\d/.test((await page.getByTestId('genus-build-time').textContent()) ?? ''));
  check('cut / nested tools enabled', !(await page.getByTestId('genus-tool-cut').isDisabled()) && !(await page.getByTestId('genus-tool-nest').isDisabled()));
  await page.keyboard.press('Delete');
  await page.keyboard.press('Control+z');
  await page.getByTestId('genus-exit').click();
  check('exit asks about unsaved changes', (await page.getByTestId('genus-exit-dialog').count()) === 1);
  await page.getByTestId('genus-exit-discard').click();
  await page.waitForTimeout(400);
  check('genus editor closed', (await page.getByTestId('genus-editor').count()) === 0);
  check('project camera kept', (await camera()) === before.cam);
  check('project undo state kept', (await page.getByTestId('undo').isDisabled()) === before.undo);
  await page.getByTestId('browser-tab-model').click();
  check('project selection kept', before.selected > 0 && (await page.locator('[data-kind="instance"].selected').count()) === before.selected);
  check('project untouched by editor keys', (await elementCount()) === before.elements);
  await page.screenshot({ path: `${OUT}/apex-genus-editor-return.png`, fullPage: true });
}

// --- Genus parameters & species (in-editor edits, Save writes them) -------
console.log('\n[14] genus parameters and species');
{
  const listSpecies = (genus) =>
    page.evaluate(async (g) => {
      const m = await import('/src/wasm/apex.ts');
      return m.apexRunQuery({ op: 'list_genus_species', genus: g }).map((r) => ({ id: r.id, name: r.name, width: r.values.width }));
    }, genus);
  await page.getByTestId('browser-tab-genera').click();
  await page.locator('[data-kind="component_def"][data-id="apex.window"]').click();
  await page.getByTestId('browser-genus-derive').click();
  await page.waitForSelector('[data-testid="genus-params-dock"]');
  await page.waitForTimeout(800);
  const genusId = (await page.getByTestId('genus-status').textContent()).match(/user\.window[\w.]*/)?.[0];
  const cols = () => page.locator('[data-testid^="genus-species-col-"]').count();
  const startCols = await cols();
  check('species copied from the base genus', startCols >= 2, String(startCols));
  const sp = await page.getByTestId('genus-species').inputValue();
  await page.getByTestId(`genus-cell-width-${sp}`).fill('1500');
  const rebuilt = await page
    .waitForFunction(() => /1500/.test(document.querySelector('[data-testid="genus-view-front"]')?.textContent ?? ''), null, { timeout: 20000 })
    .then(() => true, () => false);
  check('species value rebuilds the views', rebuilt);
  await page.getByTestId('genus-add-param').click();
  check('new param opens its form', (await page.getByTestId('genus-param-form').count()) === 1);
  await page.getByTestId('genus-param-source-genus').click();
  await page.getByTestId('genus-param-formula').fill('width +');
  await page.waitForTimeout(200);
  check('bad formula explained', (await page.getByTestId('genus-param-error-formula').count()) >= 1);
  check('build paused on errors', (await page.getByTestId('genus-build-paused').count()) === 1);
  await page.getByTestId('genus-param-formula').fill('width / 2');
  await page.waitForTimeout(600);
  check('computed value per species', (await page.getByTestId(`genus-computed-param_1-${sp}`).textContent()).trim() === '750');
  check('build resumes', (await page.getByTestId('genus-build-status').count()) === 1);
  await page.getByTestId('genus-source-sill').click();
  check('binding toggles to species', (await page.getByTestId('genus-param-row-sill').getAttribute('data-source')) === 'species');
  await page.getByTestId('genus-add-species').click();
  await page.waitForTimeout(200);
  check('species added', (await cols()) === startCols + 1);
  await page.getByTestId('genus-rename-species').click();
  await page.getByTestId('genus-species-name-input').fill('Wide 2100');
  await page.keyboard.press('Enter');
  const wide = await page.getByTestId('genus-species').inputValue();
  await page.getByTestId(`genus-cell-width-${wide}`).fill('2100');
  await page.getByTestId('genus-save').click();
  await page.waitForTimeout(400);
  check('saved: not dirty', (await page.getByTestId('genus-dirty').count()) === 0);
  const saved = await listSpecies(genusId);
  check(
    'species registered with their values',
    saved.length === startCols + 1 && saved.some((r) => r.name === 'Wide 2100' && r.width === 2.1) && saved.some((r) => r.id === sp && r.width === 1.5),
    JSON.stringify(saved),
  );
  await page.getByTestId('genus-exit').click();
  await page.waitForTimeout(300);
  check('saved genus exits without a prompt', (await page.getByTestId('genus-editor').count()) === 0);
  await page.locator(`[data-kind="component_def"][data-id="${genusId}"]`).click();
  await page.getByTestId('browser-genus-edit').click();
  await page.waitForSelector('[data-testid="genus-params-dock"]');
  await page.waitForTimeout(600);
  check('reopened: clean, species and computed param kept', (await page.getByTestId('genus-dirty').count()) === 0 && (await cols()) === startCols + 1 && (await page.getByTestId('genus-param-row-param_1').getAttribute('data-source')) === 'genus');
  await page.getByTestId(`genus-species-col-${wide}`).click();
  await page.getByTestId('genus-delete-species').click();
  await page.getByTestId('genus-save').click();
  await page.waitForTimeout(300);
  check('deleted species removed on save', (await listSpecies(genusId)).length === startCols);
  await page.getByTestId('genus-exit').click();
  const ruName = await page.evaluate(async () => {
    const i = await import('/src/i18n/index.ts');
    const prev = i.getLocale();
    i.setLocale('ru');
    const n = i.speciesDisplayName({ id: 'apex.window.single-1200x1400', name: 'Window 1200×1400 single sash' });
    const d = i.speciesDisplayName({ id: 'apex.window.t-1000x1400', name: 'Window 1000×1400 (Window 1200×1400 single sash)' });
    i.setLocale(prev);
    return [n, d];
  });
  check('species names localized in RU', ruName.every((n) => /[а-яё]/i.test(n) && !/Window|sash/.test(n)), ruName.join(' | '));
}

// --- Genus references & dimensions: place, label, flex by drag ----------
console.log('\n[15] genus references and dimensions');
{
  const at = (view, u, v) =>
    page.evaluate(([view, u, v]) => {
      const m = document.querySelector(`[data-testid="genus-view-${view}"] svg`).getScreenCTM();
      const p = new DOMPoint(u, -v).matrixTransform(m);
      return { x: p.x, y: p.y };
    }, [view, u, v]);
  const clickAt = async (view, u, v) => {
    const p = await at(view, u, v);
    await page.mouse.click(p.x, p.y);
    await page.waitForTimeout(500);
  };
  const clickRef = async (id) => {
    const bb = await page.locator(`[data-testid="genus-ref-front-${id}"] .genus-hit`).first().boundingBox();
    await page.mouse.click(bb.x + bb.width / 2, bb.y + bb.height * 0.3);
    await page.waitForTimeout(500);
  };
  await page.getByTestId('browser-tab-genera').click();
  await page.locator('[data-kind="component_def"][data-id="apex.window"]').click();
  await page.getByTestId('browser-genus-derive').click();
  await page.waitForSelector('[data-testid="genus-params-dock"]');
  await page.waitForTimeout(800);
  const genusId = (await page.getByTestId('genus-status').textContent()).match(/user\.window[\w.]*/)?.[0];
  const sp = await page.getByTestId('genus-species').inputValue();
  check('ref tools enabled', !(await page.getByTestId('genus-tool-plane').isDisabled()) && !(await page.getByTestId('genus-tool-point').isDisabled()));
  await page.getByTestId('genus-tool-plane').click();
  for (const x of [-0.6, 0.6]) await clickAt('front', x, 1.2);
  check('planes placed', await page.waitForFunction(() => document.querySelectorAll('[data-testid^="genus-ref-front-plane_"]').length === 2, null, { timeout: 5000 }).then(() => true, () => false), `${await page.locator('[data-testid^="genus-ref-front-plane_"]').count()} planes`);
  await page.getByTestId('genus-tool-dim').click();
  await clickRef('plane_1');
  await clickRef('plane_2');
  await page.keyboard.press('Escape');
  check('dim between planes', (await page.getByTestId('genus-dim-value').inputValue()) === '1200');
  await page.getByTestId('genus-dim-param').selectOption('width');
  await page.waitForTimeout(400);
  check('label shows the param', await page.waitForFunction(() => /= 1200/.test(document.querySelector('[data-testid="genus-view-front"] [data-testid="genus-dim-dim_1"]')?.textContent ?? ''), null, { timeout: 5000 }).then(() => true, () => false));
  const grip = await page.locator('[data-testid="genus-view-front"] [data-testid="genus-dim-dim_1"] .genus-dim-grip[data-end="to"]').boundingBox();
  await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2);
  await page.mouse.down();
  await page.mouse.move(grip.x + grip.width / 2 + 20, grip.y + grip.height / 2, { steps: 5 });
  await page.mouse.up();
  await page.waitForTimeout(600);
  const widened = Number(await page.getByTestId(`genus-cell-width-${sp}`).inputValue());
  check('drag flexes the species width', widened > 1200, String(widened));
  await page.getByTestId('genus-dim-value').fill('1500');
  await page.waitForTimeout(400);
  check('typed dim value writes the param', (await page.getByTestId(`genus-cell-width-${sp}`).inputValue()) === '1500');
  const rebuilt = await page
    .waitForFunction(() => /1500/.test(document.querySelector('[data-testid="genus-view-front"]')?.textContent ?? ''), null, { timeout: 20000 })
    .then(() => true, () => false);
  check('views rebuild after flex', rebuilt);
  await page.getByTestId('genus-dim-locked').check();
  const lbl = await page.locator('[data-testid="genus-view-front"] [data-testid="genus-dim-dim_1"] text').boundingBox();
  await page.mouse.move(lbl.x + lbl.width / 2, lbl.y + lbl.height / 2);
  await page.mouse.down();
  await page.mouse.move(lbl.x + lbl.width / 2 + 30, lbl.y + lbl.height / 2, { steps: 4 });
  await page.mouse.up();
  await page.waitForTimeout(300);
  check('locked dim does not flex', (await page.getByTestId('genus-flex-note').count()) === 1 && (await page.getByTestId(`genus-cell-width-${sp}`).inputValue()) === '1500');
  await page.getByTestId('genus-tool-point').click();
  await clickAt('front', 0.2, 1.5);
  await page.keyboard.press('Escape');
  check('point placed and selected', (await page.getByTestId('genus-ref-form').count()) === 1);
  await page.keyboard.press('Delete');
  check('Delete removes the selected ref', await page.waitForFunction(() => !document.querySelector('[data-testid^="genus-ref-front-point_"]'), null, { timeout: 5000 }).then(() => true, () => false));
  await page.getByTestId('genus-save').click();
  await page.waitForTimeout(400);
  const saved = await page.evaluate(async (id) => {
    const m = await import('/src/wasm/apex.ts');
    const g = m.apexRunQuery({ op: 'get_genus', id });
    return { refs: g.authored.refs?.map((r) => [r.id, r.origin?.[0]]), dims: g.authored.dims };
  }, genusId);
  check(
    'refs and locked labelled dim saved',
    saved.refs?.length === 2 && saved.refs[1][1] === '-0.6 + width' && saved.dims?.[0]?.param === 'width' && saved.dims[0].locked === true,
    JSON.stringify(saved),
  );
  await page.getByTestId('genus-exit').click();
  await page.waitForTimeout(300);
}

console.log('\n[16] genus sketches and solids');
{
  const at = (view, u, v) =>
    page.evaluate(([view, u, v]) => {
      const m = document.querySelector(`[data-testid="genus-view-${view}"] svg`).getScreenCTM();
      const p = new DOMPoint(u, -v).matrixTransform(m);
      return { x: p.x, y: p.y };
    }, [view, u, v]);
  const clickAt = async (view, u, v) => {
    const p = await at(view, u, v);
    await page.mouse.click(p.x, p.y);
    await page.waitForTimeout(350);
  };
  const clickRef = async (id) => {
    const bb = await page.locator(`[data-testid="genus-ref-front-${id}"] .genus-hit`).first().boundingBox();
    await page.mouse.click(bb.x + bb.width / 2, bb.y + bb.height * 0.3);
    await page.waitForTimeout(400);
  };
  const bbox = (view, path) =>
    page.evaluate(([view, path]) => {
      const g = document.querySelector(`[data-testid="genus-view-${view}"] [data-path="${path}"]`);
      if (!g) return null;
      const b = g.getBBox();
      return [b.x, b.x + b.width, -b.y - b.height, -b.y].map((x) => Math.round(x * 1000));
    }, [view, path]);
  const ok = (id) => page.getByTestId('genus-sketch-status').getAttribute('data-ok').then((v) => v === 'true', () => false);
  await page.getByTestId('browser-tab-genera').click();
  await page.locator('[data-kind="component_def"][data-id="apex.window"]').click();
  await page.getByTestId('browser-genus-derive').click();
  await page.waitForSelector('[data-testid="genus-params-dock"]');
  await page.waitForTimeout(800);
  const genusId = (await page.getByTestId('genus-status').textContent()).match(/user\.window[\w.]*/)?.[0];
  const sp = await page.getByTestId('genus-species').inputValue();
  check('shape tools enabled', !(await page.getByTestId('genus-tool-extrude').isDisabled()) && !(await page.getByTestId('genus-tool-box').isDisabled()));
  await page.getByTestId('genus-tool-plane').click();
  for (const x of [-0.6, 0.6]) await clickAt('front', x, 1.2);
  await page.getByTestId('genus-tool-dim').click();
  await clickRef('plane_1');
  await clickRef('plane_2');
  await page.keyboard.press('Escape');
  await page.getByTestId('genus-dim-param').selectOption('width');
  await page.keyboard.press('Escape');
  await page.getByTestId('genus-tool-line').click();
  await clickAt('front', 1.2, 0.2);
  await clickAt('front', 1.2, 1.2);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.getByTestId('genus-layout-front').click();
  await page.waitForTimeout(400);
  // An open profile is refused with a message; closing it on the first vertex fixes it.
  await page.getByTestId('genus-tool-extrude').click();
  await clickAt('front', -0.3, 2.4);
  await clickAt('front', 0.3, 2.4);
  await clickAt('front', 0.3, 2.6);
  await page.keyboard.press('Enter');
  check('open profile refused', !(await ok()) && /не замкнут|is open/.test(await page.getByTestId('genus-sketch-status').innerText()));
  await page.keyboard.press('Escape');
  if (await page.getByTestId('genus-sketch-form').count()) await page.keyboard.press('Escape');
  check('Esc leaves the sketch', (await page.getByTestId('genus-sketch-form').count()) === 0);
  // A sill board locked to the two planes and the sill.
  await page.getByTestId('genus-tool-extrude').click();
  await page.getByTestId('genus-sketch-tool-rect').click();
  await clickAt('front', -0.598, 0.75);
  await clickAt('front', 0.603, 0.898);
  const vtx = (await page.getByTestId('genus-sketch-vertices').innerText().catch(() => '')).replace(/\s+/g, ' ');
  check('rectangle closed and locked', (await ok()) && vtx.split('🔒').length === 3, `${await page.getByTestId('genus-sketch-status').innerText().catch(() => '-')} | ${vtx}`);
  await page.getByTestId('genus-sketch-finish').click();
  await page.getByTestId('genus-layout-all').click();
  await page.waitForTimeout(1200);
  check('extrude built', JSON.stringify(await bbox('front', 'extrude_1')) === '[-600,600,750,900]', JSON.stringify(await bbox('front', 'extrude_1')));
  await page.getByTestId('genus-solid-material').selectOption('stone');
  await page.getByTestId(`genus-cell-width-${sp}`).fill('1600');
  await page.getByTestId(`genus-cell-width-${sp}`).press('Enter');
  const flexed = await page
    .waitForFunction(() => {
      const g = document.querySelector('[data-testid="genus-view-front"] [data-path="extrude_1"]');
      return g && Math.round((g.getBBox().x + g.getBBox().width) * 1000) === 1000;
    }, null, { timeout: 20000 })
    .then(() => true, () => false);
  check('locked solid follows the width dim', flexed, JSON.stringify(await bbox('front', 'extrude_1')));
  // Revolve about line_1 with an angle; visible only when wide.
  await page.getByTestId('genus-layout-front').click();
  await page.waitForTimeout(400);
  await page.getByTestId('genus-tool-revolve').click();
  await page.getByTestId('genus-sketch-tool-rect').click();
  await clickAt('front', 1.3, 0.4);
  await clickAt('front', 1.4, 0.7);
  await page.getByTestId('genus-sketch-finish').click();
  await page.waitForTimeout(600);
  check('revolve uses the axis line', (await page.getByTestId('genus-solid-axis').inputValue()) === 'line_1');
  await page.getByTestId('genus-solid-angle').fill('180');
  await page.getByTestId('genus-solid-angle').press('Enter');
  await page.getByTestId('genus-solid-visible').fill('width > 1.5');
  await page.getByTestId('genus-solid-visible').press('Enter');
  // A box, turned into a void.
  await page.getByTestId('genus-tool-box').click();
  await clickAt('front', -0.1, 0.7);
  await clickAt('front', 0.1, 0.86);
  await page.waitForTimeout(500);
  await page.getByTestId('genus-solid-role-void').click();
  await page.getByTestId('genus-layout-all').click();
  await page.waitForTimeout(1200);
  check('tree lists the solids', /extrude_1[\s\S]*revolve_1[\s\S]*box_1/.test(await page.getByTestId('genus-structure').innerText()));
  await page.getByTestId(`genus-cell-width-${sp}`).fill('1200');
  await page.getByTestId(`genus-cell-width-${sp}`).press('Enter');
  const hidden = await page
    .waitForFunction(() => !document.querySelector('[data-testid="genus-view-front"] [data-path="revolve_1"]'), null, { timeout: 20000 })
    .then(() => true, () => false);
  check('visibility condition hides the revolve', hidden);
  await page.getByTestId('genus-save').click();
  await page.waitForTimeout(400);
  const saved = await page.evaluate(async (id) => {
    const m = await import('/src/wasm/apex.ts');
    return m.apexRunQuery({ op: 'get_genus', id }).authored.body;
  }, genusId);
  const [ex, rv, bx] = saved ?? [];
  check(
    'sketch solids saved',
    ex?.sketch?.[0]?.b?.[0] === 'ref.plane_2' && ex.material === 'stone' && rv?.axis === 'line_1' && rv.angle === 180 && rv.visible === 'width > 1.5' && bx?.item === 'cut' && bx.targets?.self === true,
    JSON.stringify(saved),
  );
  await page.getByTestId('genus-exit').click();
  await page.waitForTimeout(300);
}

console.log('\n[17] genus cuts, nested genera and mirror');
{
  const at = (view, u, v) =>
    page.evaluate(([view, u, v]) => {
      const m = document.querySelector(`[data-testid="genus-view-${view}"] svg`).getScreenCTM();
      const p = new DOMPoint(u, -v).matrixTransform(m);
      return { x: p.x, y: p.y };
    }, [view, u, v]);
  const clickAt = async (view, u, v) => {
    const p = await at(view, u, v);
    await page.mouse.click(p.x, p.y);
  };
  const fill = async (id, v) => {
    await page.getByTestId(id).fill(String(v));
    await page.getByTestId(id).press('Enter');
  };
  const status = () => page.getByTestId('genus-build-status').innerText().catch(() => '');
  const waitStatus = (re) =>
    page
      .waitForFunction((src) => new RegExp(src).test(document.querySelector('[data-testid="genus-build-status"]')?.textContent ?? ''), re.source, { timeout: 20000 })
      .then(() => true, () => false);
  await page.getByTestId('browser-tab-genera').click();
  await page.locator('[data-kind="component_def"][data-id="apex.door"]').click();
  await page.getByTestId('browser-genus-derive').click();
  await page.waitForSelector('[data-testid="genus-params-dock"]');
  const genusId = (await page.getByTestId('genus-status').textContent()).match(/user\.door[\w.]*/)?.[0];
  // Cut tool: a vent slot above the door, cut into the host and neighbours.
  await page.getByTestId('genus-layout-front').click();
  await page.waitForSelector('[data-testid="genus-views"][data-layout="front"]');
  await page.getByTestId('genus-tool-cut').click();
  await page.getByTestId('genus-sketch-tool-rect').click();
  await clickAt('front', -0.2, 2.25);
  await clickAt('front', 0.2, 2.45);
  await page.getByTestId('genus-sketch-finish').click();
  await page.waitForSelector('[data-testid="genus-cut-targets"]');
  check('cut tool targets the host', await page.getByTestId('genus-cut-host').isChecked());
  await page.getByTestId('genus-cut-neighbours').check();
  await page.waitForSelector('[data-testid="genus-cut-cats"]');
  await page.getByTestId('genus-cut-cat-slab').check();
  check('cut counted', await waitStatus(/вырезов: 2|cuts: 2/), await status());
  // Centre plane, then replace the inherited leaf by a nested half-width leaf.
  await page.getByTestId('genus-tool-plane').click();
  await clickAt('front', 0, 1.0);
  await page.waitForSelector('[data-testid="genus-ref-front-plane_1"]');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.getByTestId('genus-tree-infill').click();
  await page.getByTestId('genus-tab-modify').click();
  await page.getByTestId('genus-tool-delete').click();
  await page.getByTestId('genus-tab-create').click();
  await page.getByTestId('genus-tool-nest').click();
  await page.getByTestId('genus-nest-pick').selectOption('apex.opening.infill');
  await clickAt('front', -0.3, 0.3);
  await page.waitForSelector('[data-testid="genus-nested-form"]');
  await fill('genus-nested-off-x', '-width / 4');
  await fill('genus-nested-off-y', 0);
  await fill('genus-nested-bind-width', 'width / 2');
  check('nested binding table', (await page.locator('[data-testid="genus-nested-bindings"] [data-param]').count()) > 1);
  // Mirror it about the centre plane.
  await page.getByTestId('genus-tab-modify').click();
  await page.getByTestId('genus-tool-mirror').click();
  const bb = await page.locator('[data-testid="genus-ref-front-plane_1"] .genus-hit').first().boundingBox();
  await page.mouse.click(bb.x + bb.width / 2, bb.y + bb.height * 0.3);
  const mirrored = await page
    .waitForSelector('[data-testid="genus-tree-nested_1_m_1"]', { timeout: 10000 })
    .then(() => true, () => false);
  check('mirror makes a reflected copy', mirrored && (await page.getByTestId('genus-nested-mirror').isChecked()));
  await page.getByTestId('genus-tab-create').click();
  check('double door builds', await waitStatus(/(Тел|Solids): 3/), await status());
  await page.getByTestId('genus-save').click();
  await page.waitForFunction(() => document.querySelector('[data-testid="genus-editor"]')?.getAttribute('data-dirty') === 'false');
  const saved = await page.evaluate(async (id) => {
    const m = await import('/src/wasm/apex.ts');
    return m.apexRunQuery({ op: 'get_genus', id }).authored;
  }, genusId);
  const body = saved?.body ?? [];
  const cut = body.find((b) => b.item === 'cut');
  const nested = body.filter((b) => b.item === 'nested');
  check(
    'cuts, nested and mirror saved',
    cut?.targets?.host === true && JSON.stringify(cut.targets.neighbours) === '["slab"]' &&
      nested.length === 2 && nested[0].params?.width === 'width / 2' && nested[1].mirror === true &&
      (saved.remove ?? []).includes('infill'),
    JSON.stringify(saved),
  );
  // Open nested: the child genus opens in the editor (a copy for built-ins).
  await page.getByTestId('genus-tree-nested_1').click();
  await page.getByTestId('genus-nested-open').click();
  const opened = await page
    .waitForFunction(() => /opening\.infill|Заполнение|infill/i.test(document.querySelector('[data-testid="genus-status"]')?.textContent ?? ''), null, { timeout: 15000 })
    .then(() => true, () => false);
  check('open nested genus', opened, await page.getByTestId('genus-status').innerText().catch(() => '-'));
  await page.getByTestId('genus-exit').click();
  if (await page.getByTestId('genus-exit-dialog').count()) await page.getByTestId('genus-exit-discard').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
}

// --- Apply / Discard, .apexgenus, My library --------------------------------
console.log('\n[18] genus preview, file and library');
{
  const hasGenus = (id) =>
    page.evaluate(async (genusId) => {
      const m = await import('/src/wasm/apex.ts');
      return m.apexListComponents().some((c) => c.id === genusId);
    }, id);
  const sceneCount = () => page.evaluate(async () => (await import('/src/wasm/apex.ts')).apexGetScene().elements.length);
  await page.getByTestId('browser-tab-genera').click();
  await page.getByTestId('browser-new-component').click();
  await page.waitForSelector('[data-testid="genus-editor"]');
  const genusId = (await page.getByTestId('genus-status').textContent()).match(/user\.custom[\w.]*/)?.[0];
  check('new genus id', Boolean(genusId), genusId ?? '');
  await page.getByTestId('genus-name').fill('Preview box');
  const before = await sceneCount();
  await page.getByTestId('genus-tool-test').click();
  await page.waitForSelector('[data-testid="genus-test-banner"]');
  check('test preview does not keep the editor in front', await page.getByTestId('genus-editor').isHidden());
  check('preview genus is in the project', await hasGenus(genusId));
  await page.getByTestId('genus-test-discard').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="genus-test-banner"]'));
  await page.waitForSelector('[data-testid="genus-editor"]:not([hidden])');
  check('discard rolls the genus back out of the project', !(await hasGenus(genusId)));
  check('discard keeps the draft', (await page.getByTestId('genus-dirty').count()) === 1);
  check('discard restores the element count', (await sceneCount()) === before);
  await page.getByTestId('genus-tool-place').click();
  await page.waitForSelector('[data-testid="genus-test-banner"]');
  await clickCanvas(0.42, 0.48);
  await page.waitForFunction(async (n) => (await import('/src/wasm/apex.ts')).apexGetScene().elements.length > n, before);
  check('place during the test adds an instance', (await sceneCount()) > before);
  await page.getByTestId('genus-test-apply').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
  check('apply keeps the genus', await hasGenus(genusId));
  check('apply keeps the placed instance', (await sceneCount()) > before);

  await page.getByTestId('browser-tab-genera').click();
  await page.waitForFunction((id) => !!document.querySelector(`[data-kind="component_def"][data-id="${id}"]`), genusId);
  await page.locator(`[data-kind="component_def"][data-id="${genusId}"]`).click();
  await page.getByTestId('browser-genus-edit').click();
  await page.waitForSelector('[data-testid="genus-tool-export"]');
  const downloadPromise = page.waitForEvent('download');
  await page.getByTestId('genus-tool-export').click();
  const download = await downloadPromise;
  const filePath = await download.path();
  const fs = await import('node:fs');
  const exported = JSON.parse(fs.readFileSync(filePath, 'utf8'));
  check('exported apexgenus version 1', exported.format === 'apexgenus' && exported.version === 1 && exported.genus.id === genusId);
  const renamed = { ...exported, genus: { ...exported.genus, name: 'From file' } };
  const goodPath = `${filePath}.good.apexgenus`;
  fs.writeFileSync(goodPath, JSON.stringify(renamed));
  const editorChooser = page.waitForEvent('filechooser');
  await page.getByTestId('genus-tool-import').click();
  await (await editorChooser).setFiles(goodPath);
  await page.waitForFunction(() => document.querySelector('[data-testid="genus-name"]')?.value === 'From file');
  check('import loads the draft and does not apply it yet', (await page.getByTestId('genus-dirty').count()) === 1);
  const bad = { ...exported, version: 99 };
  const badPath = `${filePath}.bad.apexgenus`;
  fs.writeFileSync(badPath, JSON.stringify(bad));
  await page.getByTestId('genus-exit').click();
  if (await page.getByTestId('genus-exit-dialog').count()) await page.getByTestId('genus-exit-discard').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));

  await page.getByTestId('browser-tab-genera').click();
  const badChooser = page.waitForEvent('filechooser');
  await page.getByTestId('genus-library-import').click();
  (await badChooser).setFiles(badPath);
  await page.waitForSelector('[data-testid="genus-library-error"]');
  const badMsg = await page.getByTestId('genus-library-error').innerText();
  check('newer genus file is refused', /version 99/i.test(badMsg) && /1/.test(badMsg), badMsg);

  fs.writeFileSync(goodPath, JSON.stringify(exported));
  const goodChooser = page.waitForEvent('filechooser');
  await page.getByTestId('genus-library-import').click();
  (await goodChooser).setFiles(goodPath);
  await page.waitForFunction((id) => !!document.querySelector(`[data-kind="component_def"][data-id="${id}"]`), genusId);

  await page.locator(`[data-kind="component_def"][data-id="${genusId}"]`).click();
  await page.getByTestId('browser-genus-edit').click();
  await page.waitForSelector('[data-testid="genus-tool-library"]');
  await page.getByTestId('genus-tool-library').click();
  await page.waitForSelector('[data-testid="genus-library-note"]');
  await page.getByTestId('genus-exit').click();
  if (await page.getByTestId('genus-exit-dialog').count()) await page.getByTestId('genus-exit-discard').click();
  await page.waitForFunction(() => !document.querySelector('[data-testid="genus-editor"]'));
  await page.getByTestId('file-menu-summary').click();
  await page.getByTestId('new-project').click();
  // A dirty model asks with the in-app confirm. The native dialog is gone.
  await page.waitForSelector('[data-testid="confirm-dialog"]');
  await page.getByTestId('confirm-accept').click();
  await page.waitForFunction((id) => !document.querySelector(`[data-kind="component_def"][data-id="${id}"]`), genusId);
  check('library survives a new project', (await page.getByTestId(`genus-library-row-${genusId}`).count()) === 1);
  await page.getByTestId(`genus-library-insert-${genusId}`).click();
  await page.waitForFunction((id) => !!document.querySelector(`[data-kind="component_def"][data-id="${id}"]`), genusId);
  check('insert from my library', await hasGenus(genusId));
  await page.getByTestId(`genus-library-delete-${genusId}`).click();
  await page.getByTestId(`genus-library-confirm-delete-${genusId}`).click();
  await page.waitForFunction((id) => !document.querySelector(`[data-testid="genus-library-row-${id}"]`), genusId);
  check('deleted from my library', (await page.getByTestId('genus-library-empty').count()) === 1);
}

// Sample park: a ravine with draped coverings, benches, trees, and lights.
{
  console.log('[park]');
  await page.evaluate(() => window.__apexTest.loadSamplePark());
  await page.waitForFunction(() =>
    window.__apexTest.api.listElements().some((el) => el.component_id === 'apex.terrain'),
  );
  const park = await page.evaluate(() => {
    const els = window.__apexTest.api.listElements();
    const scene = window.__apexTest.api.getScene();
    const count = (id) => els.filter((el) => el.component_id === id).length;
    const kinds = new Set((scene.elements ?? []).map((el) => el.surface_kind).filter(Boolean));
    const species = { pole: 0, bollard: 0, ground: 0 };
    for (const light of els.filter((el) => el.component_id === 'apex.light')) {
      window.__apexTest.api.selectElement(light.id);
      const params = window.__apexTest.api.getSelected()?.params ?? {};
      if (params.bollard === true) species.bollard += 1;
      else if (params.ground === true) species.ground += 1;
      else species.pole += 1;
    }
    let draped = 0;
    let flat = 0;
    for (const surface of els.filter((el) => el.component_id === 'apex.site_surface')) {
      window.__apexTest.api.selectElement(surface.id);
      const mode = window.__apexTest.api.getSelected()?.params?.placement_mode;
      if (mode === 'draped') draped += 1;
      if (mode === 'flat') flat += 1;
    }
    window.__apexTest.api.selectElement(null);
    const views = scene.views ?? [];
    return {
      terrain: count('apex.terrain'),
      bench: count('apex.bench'),
      tree: count('apex.tree'),
      light: count('apex.light'),
      kinds: [...kinds],
      species,
      draped,
      flat,
      plan: views.some((view) => view.kind?.kind === 'plan' && String(view.name).includes('sample.park.level')),
      three: views.some((view) => view.kind?.kind === 'three_d'),
      selected: window.__apexTest.api.getScene().selected_id,
    };
  });
  check('park has terrain', park.terrain === 1, JSON.stringify(park));
  check('park has draped lawn and path', park.kinds.includes('lawn') && park.kinds.includes('path') && park.draped >= 3, JSON.stringify(park));
  check('park has a flat plaza', park.kinds.includes('paved') && park.flat >= 1, JSON.stringify(park));
  check('park has benches and trees', park.bench >= 8 && park.tree >= 10, JSON.stringify(park));
  check('park has pole and bollard lights', park.species.pole >= 4 && park.species.bollard >= 3, JSON.stringify(park));
  check('park has a plan view and a 3D view', park.plan && park.three, JSON.stringify(park));
  check('park leaves nothing selected', park.selected == null, JSON.stringify(park.selected));
  await page.getByTestId('browser-tab-model').click();
  await page.getByTestId('view-plan').click();
  await page.evaluate(() => window.__apexTest.setCamera({ target: [0, 0, 3], distance: 52 }));
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${OUT}/apex-sample-park-plan.png` });
  // Plan pick: a tree's canopy cloud and trunk ring are not meshes in plan, but
  // a click inside them selects the tree over the lawn under it. Bare lawn
  // stays pickable.
  await page.keyboard.press('Escape');
  await page.evaluate(() => window.__apexTest.setCamera({ target: [-14, 0, 4], distance: 20 }));
  await page.waitForTimeout(250);
  const planClick = async (x, z) => {
    const q = await page.evaluate(([x, z]) => window.__apexTest.worldToClient([x, 0, z]), [x, z]);
    await page.mouse.click(q[0], q[1]);
    await page.waitForTimeout(250);
    const hit = await page.evaluate(() => {
      const s = window.__apexTest.api.getSelected();
      return s ? { id: s.component_id, at: s.anchors?.[0] ?? null } : null;
    });
    await page.keyboard.press('Escape');
    return hit;
  };
  const isTree = (hit) =>
    hit?.id === 'apex.tree' && Math.abs(hit.at[0] + 14) < 0.05 && Math.abs(hit.at[2] - 3.2) < 0.05;
  const inside = await planClick(-12.8, 3.7);
  check('plan: click inside the canopy cloud selects the tree', isTree(inside), JSON.stringify(inside));
  check('plan: click on the trunk ring selects the tree', isTree(await planClick(-14, 3.2)), '');
  check('plan: click on the cloud edge selects the tree', isTree(await planClick(-14 + 1.9, 3.2)), '');
  const lawn = await planClick(-20, 5.5);
  check('plan: lawn away from a tree is still pickable', lawn?.id === 'apex.site_surface', JSON.stringify(lawn));
  await page.getByTestId('view-3d').click();
  await page.evaluate(() =>
    window.__apexTest.setCamera({ target: [0, 1.4, 4], distance: 68, yaw: 0.85, pitch: 0.62 }),
  );
  await page.waitForTimeout(250);
  await page.screenshot({ path: `${OUT}/apex-sample-park-3d.png` });
  await page.getByTestId('tool-type-point').click();
  check(
    'park genera share the site point group',
    (await page.getByTestId('tool-place:apex.bench').count()) === 1 &&
      (await page.getByTestId('tool-place:apex.tree').count()) === 1 &&
      (await page.getByTestId('tool-place:apex.light').count()) === 1 &&
      (await page.getByTestId('tool-group-point-apex.site').count()) === 1,
  );
  await page.keyboard.press('Escape');
}

// Mobile: the tool panel stays inside the phone and does not widen the page.
{
  const mctx = await browser.newContext({ ...devices['iPhone 13'], viewport: { width: 390, height: 780 } });
  const mp = await mctx.newPage();
  // `load`, not `networkidle`: kernel workers of the first page can keep the
  // dev server busy on slow runners.
  await mp.addInitScript(() => {
    localStorage.removeItem('apex.project');
    localStorage.setItem('apex.gettingStarted.dismissed', '1');
  });
  await mp.goto(BASE, { waitUntil: 'load', timeout: 90000 });
  await mp.waitForSelector('[data-testid="tool-panel"]', { timeout: 90000 });
  const dims = await mp.evaluate(() => ({ doc: document.documentElement.scrollWidth }));
  check('mobile page does not scroll sideways', dims.doc <= 390);
  await mp.getByTestId('tool-type-linear').click();
  await mp.waitForSelector('[data-testid="tool-flyout"]');
  const fly = await mp.getByTestId('tool-flyout').boundingBox();
  check(
    'mobile flyout stays inside the viewport',
    !!fly && fly.x >= 0 && fly.x + fly.width <= 390,
    fly ? `x ${fly.x} w ${fly.width}` : 'missing',
  );
  await mp.keyboard.press('Escape');
  await mp.locator('.mobile-menu-fab').click();
  await mp.getByRole('tab', { name: 'Project' }).click();
  await mp.getByTestId('browser-tab-genera').click();
  await mp.waitForSelector('[data-testid="genus-library"]');
  await mp.getByTestId('browser-new-component').click();
  await mp.waitForSelector('[data-testid="genus-mobile-params"]');
  check('phone genus editor has no place or test tools', (await mp.getByTestId('genus-tool-place').count()) === 0 && (await mp.getByTestId('genus-tool-test').count()) === 0);
  await mp.getByTestId('genus-mobile-params').click();
  await mp.waitForSelector('[data-testid="genus-mobile-params-sheet"]');
  await mp.screenshot({ path: `${OUT}/apex-phone-genus.png` });
  await mctx.close();
}
await browser.close();

if (failures.length > 0) {
  console.error(`\n${failures.length} check(s) failed:\n  - ${failures.join('\n  - ')}`);
  process.exitCode = 1;
} else {
  console.log('\nall checks passed');
}
