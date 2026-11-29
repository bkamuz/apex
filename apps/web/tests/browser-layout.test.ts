import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  browserDetailText,
  parseBrowserViewPrefs,
  passesKindFilter,
} from '../src/ui/browserLayout.ts';

const wall = { name: 'Wall 1', levelName: 'Ground floor', profileName: 'Wall' };

test('automatic detail follows the group and skips a repeated name', () => {
  assert.equal(browserDetailText(wall, 'auto', 'category'), 'Ground floor');
  assert.equal(browserDetailText(wall, 'auto', 'level'), 'Wall');
  assert.equal(browserDetailText(wall, 'none', 'category'), '');
  assert.equal(
    browserDetailText({ name: 'Kitchen', levelName: 'Ground floor', profileName: 'Kitchen' }, 'auto', 'level'),
    '',
  );
  assert.equal(browserDetailText({ name: 'A', levelName: '—', profileName: '' }, 'level', 'none'), '');
});

test('kind filters keep genera rows and honor an empty show list', () => {
  assert.equal(passesKindFilter('instance', ['instance', 'space', 'datum']), true);
  assert.equal(passesKindFilter('grid_axis', ['instance']), false);
  assert.equal(passesKindFilter('type', []), true);
  assert.equal(passesKindFilter('space', []), false);
});

test('stored browser view falls back field by field', () => {
  const parsed = parseBrowserViewPrefs('{"groupBy":"level","show":["space","nope"]}');
  assert.equal(parsed.groupBy, 'level');
  assert.equal(parsed.density, 'comfortable');
  assert.deepEqual(parsed.show, ['space']);
  assert.equal(parseBrowserViewPrefs('{').groupBy, 'category');
  assert.deepEqual(parseBrowserViewPrefs(null).show, ['instance', 'space', 'datum']);
});
