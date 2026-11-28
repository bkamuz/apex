import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { ViewDto } from '../src/types.ts';
import { reconcileDocumentTabs } from '../src/ui/documentTabs.ts';

const settings = {
  scale: 100,
  category_visible: {},
  detail_level: 'medium' as const,
  edge_style: 'simple' as const,
};

function plan(id: string, levelId: string): ViewDto {
  return {
    id,
    name: `${levelId} — Plan`,
    type_label: 'Plan',
    kind: {
      kind: 'plan',
      level_id: levelId,
      cut_height: 1.2,
      view_range_top: 2,
      view_range_bottom: 0,
    },
    settings,
  };
}

function threeD(id: string): ViewDto {
  return {
    id,
    name: '3D View',
    type_label: '3D',
    kind: {
      kind: 'three_d',
      camera: { target: [0, 0, 0], distance: 10, yaw: 0, pitch: 0 },
      projection: 'perspective',
    },
    settings,
  };
}

test('a replaced project rebinds dead view tabs to the active plan and 3D', () => {
  const open = [
    { kind: 'view' as const, id: 'old-plan' },
    { kind: 'view' as const, id: 'old-3d' },
  ];
  const views = [plan('upper', 'L1'), plan('ground', 'L0'), threeD('td')];
  const next = reconcileDocumentTabs(open, open[0], open[1], views, [], 'L0');
  assert.deepEqual(next?.open, [
    { kind: 'view', id: 'ground' },
    { kind: 'view', id: 'td' },
  ]);
  assert.equal(next?.active?.id, 'ground');
});

test('tabs that still exist are left alone', () => {
  const open = [{ kind: 'view' as const, id: 'ground' }];
  const views = [plan('ground', 'L0'), threeD('td')];
  assert.equal(reconcileDocumentTabs(open, open[0], null, views, [], 'L0'), null);
});

test('closing every tab does not reopen the defaults', () => {
  const views = [plan('ground', 'L0'), threeD('td')];
  assert.equal(reconcileDocumentTabs([], null, null, views, [], 'L0', false), null);
});

test('an empty tab strip seeds the active plan and the 3D view', () => {
  const views = [plan('upper', 'L1'), threeD('td'), plan('ground', 'L0')];
  const next = reconcileDocumentTabs([], null, null, views, [], 'L0', true);
  assert.deepEqual(
    next?.open.map((tab) => tab.id),
    ['ground', 'td'],
  );
});
