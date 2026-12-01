// The park sample is a valid scene: terrain, coverings, and the new genera.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initApp, initSync } from '../src/wasm/pkg/apex_wasm.js';
import { buildParkSampleProject } from '../src/ui/parkSample.ts';
import {
  apexGetScene,
  apexGetSelected,
  apexListElements,
  apexSelectElement,
  apexUpdateElement,
} from '../src/wasm/apex.ts';

const wasm = readFileSync(new URL('../src/wasm/pkg/apex_wasm_bg.wasm', import.meta.url));
initSync({ module: wasm });
initApp();

test('the park sample is a composed scene with nothing selected', () => {
  const scene = buildParkSampleProject();
  assert.equal(scene.selected_id ?? null, null);
  const elements = scene.elements ?? [];
  const count = (id: string) => elements.filter((el) => el.component_id === id).length;
  assert.equal(count('apex.terrain'), 1);
  assert.ok(count('apex.site_surface') >= 4, `surfaces ${count('apex.site_surface')}`);
  assert.ok(count('apex.bench') >= 8, `benches ${count('apex.bench')}`);
  assert.ok(count('apex.tree') >= 10, `trees ${count('apex.tree')}`);
  assert.ok(count('apex.light') >= 10, `lights ${count('apex.light')}`);

  const kinds = new Set(elements.map((el) => el.surface_kind).filter(Boolean));
  assert.ok(kinds.has('lawn'), [...kinds].join(','));
  assert.ok(kinds.has('path'));
  assert.ok(kinds.has('paved'));
  assert.ok(kinds.has('gravel'));

  const views = scene.views ?? [];
  assert.ok(views.some((view) => view.kind.kind === 'plan' && view.name.includes('sample.park.level')));
  assert.ok(views.some((view) => view.kind.kind === 'three_d'));
  assert.equal(scene.levels.length, 1);
  assert.equal(scene.levels[0]?.name, 'sample.park.level');

  const listed = apexListElements();
  const lights = listed.filter((el) => el.component_id === 'apex.light');
  const species = { pole: 0, bollard: 0, ground: 0 };
  for (const light of lights) {
    apexSelectElement(light.id);
    const params = apexGetSelected()?.params ?? {};
    const id = String(params.species ?? '');
    if (params.bollard === true || id.includes('bollard')) species.bollard += 1;
    else if (params.ground === true || id.includes('ground')) species.ground += 1;
    else species.pole += 1;
  }
  apexSelectElement(null);
  assert.ok(species.pole >= 4, JSON.stringify(species));
  assert.ok(species.bollard >= 3, JSON.stringify(species));
  assert.ok(species.ground >= 3, JSON.stringify(species));

  const surfaces = listed.filter((el) => el.component_id === 'apex.site_surface');
  const modes = { draped: 0, flat: 0 };
  for (const surface of surfaces) {
    apexSelectElement(surface.id);
    const mode = apexGetSelected()?.params?.placement_mode;
    if (mode === 'draped') modes.draped += 1;
    if (mode === 'flat') modes.flat += 1;
  }
  apexSelectElement(null);
  assert.ok(modes.draped >= 3, JSON.stringify(modes));
  assert.ok(modes.flat >= 1, JSON.stringify(modes));

  const mesh = apexGetScene();
  const normals = mesh.normals;
  const indices = mesh.indices;
  const picks = mesh.pick_ids;
  const lightPicks = new Set(
    (mesh.elements ?? []).filter((el) => el.component_id === 'apex.light').map((el) => el.pick_id),
  );
  let emissive = 0;
  let pool = 0;
  const triCount = indices.length / 3;
  for (let t = 0; t < triCount; t += 1) {
    if (!lightPicks.has(Number(picks[t] ?? 0))) continue;
    const v = indices[t * 3] ?? 0;
    const tag = Math.hypot(normals[v * 3] ?? 0, normals[v * 3 + 1] ?? 0, normals[v * 3 + 2] ?? 0);
    if (tag > 3.5 && tag < 4.5) emissive += 1;
    if (tag > 5.5 && tag < 6.5) pool += 1;
  }
  assert.ok(emissive > 0, 'lamp heads are tagged emissive');
  assert.equal(pool, 0, 'lights draw no ground disc');

  const bench = listed.find((el) => el.component_id === 'apex.bench');
  assert.ok(bench);
  const started = performance.now();
  apexUpdateElement(bench.id, { length: 2.05 });
  const ms = performance.now() - started;
  assert.ok(ms < 80, `bench edit ${ms.toFixed(2)} ms`);
  apexSelectElement(null);
  assert.equal(apexGetScene().selected_id ?? null, null);
});
