import { test } from 'node:test';
import assert from 'node:assert/strict';
import { buildToolPanel, showModifyPanel } from '../src/ui/toolPanel/buildToolPanel.ts';
import { flyoutOffsetPx } from '../src/ui/toolPanel/flyoutPlace.ts';
import { resolveToolGeometry } from '../src/plugins/toolGeometry.ts';
import { loadToolPanelCollapsed, loadToolPanelType, saveToolPanelType } from '../src/ui/toolPanel/prefs.ts';
import type { Tool, ToolGeometry } from '../src/tools/Tool.ts';

function tool(partial: Partial<Tool> & Pick<Tool, 'id'>): Tool {
  return {
    label: partial.id,
    descriptor: { purpose: 'test' },
    hint: () => '',
    ...partial,
  };
}

test('built-ins land on geometric types, fence and pitched roof stay off the panel', () => {
  const tools: Tool[] = [
    tool({ id: 'select', group: 'select' }),
    tool({ id: 'place:apex.wall', group: 'create', tab: { id: 'apex.building', label: 'Building' }, componentId: 'apex.wall' }),
    tool({ id: 'place:apex.beam', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.stair', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.pipe', group: 'create', tab: { id: 'apex.engineering', label: 'Engineering' } }),
    tool({ id: 'place:apex.duct', group: 'create', tab: { id: 'apex.engineering', label: 'Engineering' } }),
    tool({ id: 'place:apex.cable_tray', group: 'create', tab: { id: 'apex.engineering', label: 'Engineering' } }),
    tool({ id: 'place:apex.site_line', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.column', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.door', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.window', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.gate', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.bench', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.tree', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.light', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.slab', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.roof', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'place:apex.roof.pitched', hideFromRibbon: true, componentId: 'apex.roof.pitched' }),
    tool({ id: 'place:apex.slab_opening', group: 'create', tab: { id: 'apex.building', label: 'Building' } }),
    tool({ id: 'space', group: 'create', tab: { id: 'apex.spaces', label: 'Spaces' } }),
    tool({ id: 'detect-rooms', group: 'create', tab: { id: 'apex.spaces', label: 'Spaces' } }),
    tool({ id: 'place:apex.site_surface', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'place:apex.terrain', group: 'create', tab: { id: 'apex.site', label: 'Site' } }),
    tool({ id: 'level', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'ref-point', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'ref-plane', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'construction-line', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'grid-axis', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'section-cut', group: 'create', tab: { id: 'apex.basics', label: 'Reference' } }),
    tool({ id: 'apex.dimension', group: 'create', tab: { id: 'apex.annotate', label: 'Annotate' } }),
    tool({ id: 'apex.text_note', group: 'create', tab: { id: 'apex.annotate', label: 'Annotate' } }),
    tool({ id: 'place:apex.fence', group: 'create', componentId: 'apex.fence' }),
    tool({ id: 'apex.move', group: 'transform' }),
    tool({ id: 'apex.copy', group: 'transform' }),
    tool({ id: 'apex.parent', group: 'transform' }),
    tool({ id: 'apex.detach', group: 'transform' }),
    tool({ id: 'apex.booleanTool', group: 'transform' }),
  ];
  const panel = buildToolPanel(tools);
  const ids = (type: ToolGeometry) =>
    panel.types
      .concat(panel.modify ? [panel.modify] : [])
      .filter((section) => section.id === type)
      .flatMap((section) => section.groups.flatMap((group) => group.tools.map((item) => item.id)));
  assert.deepEqual(ids('linear'), [
    'place:apex.wall',
    'place:apex.beam',
    'place:apex.stair',
    'place:apex.pipe',
    'place:apex.duct',
    'place:apex.cable_tray',
    'place:apex.site_line',
  ]);
  assert.deepEqual(ids('point'), [
    'place:apex.column',
    'place:apex.door',
    'place:apex.window',
    'place:apex.gate',
    'place:apex.bench',
    'place:apex.tree',
    'place:apex.light',
  ]);
  assert.deepEqual(ids('area'), [
    'place:apex.slab',
    'place:apex.roof',
    'place:apex.slab_opening',
    'space',
    'detect-rooms',
    'place:apex.site_surface',
    'place:apex.terrain',
  ]);
  assert.deepEqual(ids('grids'), ['level', 'ref-point', 'ref-plane', 'construction-line', 'grid-axis', 'section-cut']);
  assert.deepEqual(ids('annotation'), ['apex.dimension', 'apex.text_note']);
  assert.deepEqual(panel.modify?.groups[0]?.tools.map((item) => item.id), [
    'apex.move',
    'apex.copy',
    'apex.parent',
    'apex.detach',
    'apex.booleanTool',
  ]);
  assert.equal(resolveToolGeometry(tool({ id: 'place:apex.fence' })), null);
  assert.equal(resolveToolGeometry(tool({ id: 'place:apex.roof.pitched', hideFromRibbon: true })), null);

  const linear = panel.types.find((section) => section.id === 'linear');
  assert.deepEqual(
    linear?.groups.map((group) => group.id),
    ['apex.building', 'apex.engineering', 'apex.site'],
  );
  assert.equal(showModifyPanel(0, 'select', tools), false);
  assert.equal(showModifyPanel(1, 'select', tools), true);
  assert.equal(showModifyPanel(0, 'apex.move', tools), true);
});

test('an upward flyout stays above its button and inside the panel', () => {
  assert.equal(flyoutOffsetPx(200, 72, 248, 800), 112);
  assert.equal(flyoutOffsetPx(0, 40, 248, 800), 0);
  assert.equal(flyoutOffsetPx(700, 72, 248, 800), 552);
  assert.equal(flyoutOffsetPx(10, 40, 300, 280), 0);
});

test('a user point genus without a map entry still gets a type from placement', () => {
  const furniture = tool({
    id: 'place:category:furniture',
    group: 'create',
    tab: { id: 'apex.building', label: 'Building' },
    componentId: 'acme.planter',
    placementKind: () => 'point',
  });
  assert.equal(resolveToolGeometry(furniture), 'point');
  const panel = buildToolPanel([furniture]);
  assert.equal(panel.types[0]?.id, 'point');
  assert.equal(panel.types[0]?.groups[0]?.tools[0]?.id, 'place:category:furniture');
});

test('an explicit geometry field wins over the id map', () => {
  const wall = tool({ id: 'place:apex.wall', geometry: 'area' });
  assert.equal(resolveToolGeometry(wall), 'area');
});

test('last opened type round-trips through storage', () => {
  const mem = new Map<string, string>();
  const storage = {
    getItem: (key: string) => mem.get(key) ?? null,
    setItem: (key: string, value: string) => void mem.set(key, value),
  };
  assert.equal(loadToolPanelType(storage), null);
  assert.equal(loadToolPanelCollapsed(storage), false);
  saveToolPanelType(storage, 'linear');
  assert.equal(loadToolPanelType(storage), 'linear');
  storage.setItem('apex.toolPanel.collapsed', '1');
  assert.equal(loadToolPanelCollapsed(storage), true);
  storage.setItem('apex.toolPanel.type', 'nope');
  assert.equal(loadToolPanelType(storage), null);
});

test('building the panel stays well under a frame', () => {
  const tools: Tool[] = [];
  for (let i = 0; i < 80; i++) {
    tools.push(
      tool({
        id: `place:user.${i}`,
        group: 'create',
        tab: { id: i % 2 === 0 ? 'apex.building' : 'apex.site', label: 'X' },
        placementKind: () => (i % 3 === 0 ? 'point' : 'two_point'),
      }),
    );
  }
  const start = performance.now();
  for (let i = 0; i < 200; i++) buildToolPanel(tools);
  const perCall = (performance.now() - start) / 200;
  assert.ok(perCall < 1, `panel build ${perCall.toFixed(3)} ms`);
});
