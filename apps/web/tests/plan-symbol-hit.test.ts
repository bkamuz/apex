import assert from 'node:assert/strict';
import test from 'node:test';
import { symbolHit, symbolLoops } from '../src/viewport/planSymbolHit.ts';

/** Closed polygon as segment floats (x y z x y z), at y = 0. */
function ring(cx: number, cz: number, r: number, n: number, wobble = 0): number[] {
  const pts = Array.from({ length: n }, (_, i) => {
    const a = (i / n) * Math.PI * 2;
    const k = r * (1 + wobble * Math.sin(a * 3));
    return [cx + k * Math.cos(a), cz + k * Math.sin(a)];
  });
  return pts.flatMap((p, i) => {
    const q = pts[(i + 1) % n]!;
    return [p[0]!, 0, p[1]!, q[0]!, 0, q[1]!];
  });
}

test('a tree symbol is a canopy area and a trunk ring, both owned by the tree', () => {
  const lines = [...ring(0, 0, 2.3, 36, 0.1), ...ring(0, 0, 0.13, 10)];
  const picks = new Array(lines.length / 6).fill(7);
  const loops = symbolLoops(lines, picks);
  assert.equal(loops.length, 2);
  assert.equal(symbolHit(loops, 1.2, 0.4), 7, 'inside the cloud');
  assert.equal(symbolHit(loops, 0.02, 0.02), 7, 'on the trunk ring');
  assert.equal(symbolHit(loops, 3.5, 0), null, 'outside the cloud');
});

test('open symbol chains (door swing, glazing) are not areas', () => {
  const arc = [0, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 1];
  assert.equal(symbolLoops(arc.slice(0, 12), [3, 3]).length, 0);
});

test('the right tree wins, an excluded one is skipped, the smaller outline is preferred', () => {
  const lines = [...ring(0, 0, 2, 24), ...ring(10, 0, 2, 24), ...ring(0, 0, 0.8, 12)];
  const picks = [
    ...new Array(24).fill(1),
    ...new Array(24).fill(2),
    ...new Array(12).fill(9),
  ];
  const loops = symbolLoops(lines, picks);
  assert.equal(symbolHit(loops, 10.5, 0.2), 2);
  assert.equal(symbolHit(loops, 1.5, 0), 1);
  assert.equal(symbolHit(loops, 0.2, 0.2), 9, 'inner outline first');
  assert.equal(symbolHit(loops, 0.2, 0.2, (p) => p === 9), 1, 'pickAll skips what it found');
  assert.equal(symbolHit(loops, 5, 5), null, 'bare lawn');
});
