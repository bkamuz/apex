/**
 * Plan symbols (a tree's canopy cloud, …) are drawn lines, not meshes, so the
 * colour-id pick pass cannot see them. A closed symbol outline is still an
 * area a click can land in: the owner of the outline that contains the point.
 */

export interface SymbolLoop {
  /** Pick id of the element that draws the outline. */
  pick: number;
  /** Plan points (x, z), in order. */
  points: [number, number][];
}

const JOIN = 1e-4;

/**
 * Chain consecutive segments of one owner into closed outlines.
 * `lines` holds six floats per segment (x0 y0 z0 x1 y1 z1), `picks` the owner
 * of each segment. Open chains (a door's swing, a window's glazing) are not areas.
 */
export function symbolLoops(lines: ArrayLike<number>, picks: ArrayLike<number>): SymbolLoop[] {
  const out: SymbolLoop[] = [];
  const n = Math.min(picks.length, Math.floor(lines.length / 6));
  let run: [number, number][] = [];
  let owner = 0;
  const near = (a: [number, number], b: [number, number]) =>
    Math.abs(a[0] - b[0]) < JOIN && Math.abs(a[1] - b[1]) < JOIN;
  for (let i = 0; i < n; i++) {
    const pick = picks[i]!;
    const a: [number, number] = [lines[i * 6]!, lines[i * 6 + 2]!];
    const b: [number, number] = [lines[i * 6 + 3]!, lines[i * 6 + 5]!];
    const last = run[run.length - 1];
    if (!last || pick !== owner || !near(last, a)) {
      run = [a];
      owner = pick;
    }
    if (near(b, run[0]!)) {
      if (run.length >= 3) out.push({ pick, points: run });
      run = [];
      continue;
    }
    run.push(b);
  }
  return out;
}

function inside(points: [number, number][], x: number, z: number): boolean {
  let in_ = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [xi, zi] = points[i]!;
    const [xj, zj] = points[j]!;
    if (zi > z !== zj > z && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) in_ = !in_;
  }
  return in_;
}

function area(points: [number, number][]): number {
  let sum = 0;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    sum += points[j]![0] * points[i]![1] - points[i]![0] * points[j]![1];
  }
  return Math.abs(sum) / 2;
}

/** Owner of the smallest outline containing (x, z), skipping `exclude`. */
export function symbolHit(
  loops: readonly SymbolLoop[],
  x: number,
  z: number,
  exclude: (pick: number) => boolean = () => false,
): number | null {
  let best: { pick: number; area: number } | null = null;
  for (const loop of loops) {
    if (exclude(loop.pick) || !inside(loop.points, x, z)) continue;
    const a = area(loop.points);
    if (!best || a < best.area) best = { pick: loop.pick, area: a };
  }
  return best?.pick ?? null;
}
