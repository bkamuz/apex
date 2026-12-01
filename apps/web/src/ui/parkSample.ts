import {
  apexCreateElement,
  apexGetScene,
  apexListElements,
  apexNewProject,
  apexRenameLevel,
  apexRenameView,
  apexSelectElement,
  apexSetSlabShape,
} from "../wasm/apex";
import type { ParamValue, SceneDto, ViewKindDto } from "../types";

/**
 * A small modern ravine park, in the character of a reconstructed Ukrainian
 * yar (Sarzhin Yar): a hilly depression, a gentle south entrance, a paved
 * arrival plaza, a path that winds down the valley and back up the north
 * slope, lawn on the hills, a gravel seat on the west hillock, trees,
 * benches, pole lights and low lights. The plan is original.
 *
 * The level name is the catalog key `sample.park.level`.
 *
 * X is east, Z is north. The valley floor sits near the level so the plan
 * cut still shows it; the rims are 4–6 m higher.
 */

const LEVEL = "sample.park.level";

type XZ = [number, number];

/** Boundary, clockwise from the south-west. Heights are metres above the level. */
const RIM: Array<[number, number, number]> = [
  [-26, -18, 0.35],
  [26, -18, 0.42],
  [28, 6, 4.6],
  [16, 24, 5.6],
  [-4, 26, 5.8],
  [-26, 18, 5.1],
  [-28, 2, 4.2],
];

/** Interior control points: a flat entrance pad, the valley, and hillocks. */
const RELIEF: Array<[number, number, number]> = [
  [-8, -15.2, 0.22],
  [6, -15.2, 0.22],
  [6, -8.6, 0.22],
  [-8, -8.6, 0.22],
  [-1, -14, 0.22],
  [-1, -11.5, 0.22],
  [-1, -9.2, 0.22],
  [2, -12, 0.22],
  [-4, -12, 0.22],
  [0, -4, 0.16],
  [-2.2, 4, 0.08],
  [2.4, 10, 0.3],
  [0.4, 16, 0.95],
  [-16, 1, 3.4],
  [-14, 13, 4.1],
  [15, 2, 2.8],
  [13, 14, 3.7],
  [8, 7, 1.45],
  [-18, -6, 2.15],
  [18, -7, 1.7],
  [-6, 21, 4.5],
  [6, 21, 4.3],
];

/** Valley promenade, south entrance to the north rim. */
const PROMENADE: XZ[] = [
  [0, -12],
  [-1.6, -6],
  [2.4, -0.5],
  [-2.6, 5],
  [2.5, 10.5],
  [-1.1, 15],
  [0.6, 19.2],
];

/** Side path off the valley up the west hillock. */
const SIDE: XZ[] = [
  [-2.6, 5],
  [-8, 6.2],
  [-13, 9],
  [-17.2, 12.4],
];

function planLevelId(kind: ViewKindDto): string | null {
  switch (kind.kind) {
    case "plan":
      return kind.level_id;
    case "three_d":
    case "section":
      return null;
    default: {
      const neverKind: never = kind;
      return neverKind;
    }
  }
}

function xz(x: number, z: number): [number, number, number] {
  return [x, 0, z];
}

function lastId(componentId: string): string | undefined {
  const hits = apexListElements().filter((e) => e.component_id === componentId);
  return hits[hits.length - 1]?.id;
}

/** People face (fx, fz). Local +z is that direction. */
function faceYaw(fx: number, fz: number): number {
  return Math.atan2(fx, fz);
}

/** A pole head reaches along local +x, toward (dx, dz). */
function armYaw(dx: number, dz: number): number {
  const len = Math.hypot(dx, dz) || 1;
  return Math.atan2(-dz / len, dx / len);
}

function point(
  id: string,
  x: number,
  z: number,
  yaw: number,
  params: Record<string, ParamValue>,
): void {
  apexCreateElement(id, [xz(x, z)], params, yaw, "point");
}

function ring(id: string, pts: XZ[], params: Record<string, ParamValue>): string {
  apexCreateElement(
    id,
    pts.map(([x, z]) => xz(x, z)),
    params,
    0,
    "polyline",
  );
  const created = lastId(id);
  if (!created) throw new Error(`parkSample: ${id} was not created`);
  return created;
}

/** Constant-width ribbon around a centreline. Turns stay gentle. */
function ribbon(center: XZ[], half: number): XZ[] {
  const left: XZ[] = [];
  const right: XZ[] = [];
  for (let i = 0; i < center.length; i += 1) {
    const prev = center[Math.max(0, i - 1)]!;
    const next = center[Math.min(center.length - 1, i + 1)]!;
    let dx = next[0] - prev[0];
    let dz = next[1] - prev[1];
    const len = Math.hypot(dx, dz) || 1;
    dx /= len;
    dz /= len;
    const [x, z] = center[i]!;
    left.push([x - dz * half, z + dx * half]);
    right.push([x + dz * half, z - dx * half]);
  }
  return [...left, ...right.reverse()];
}

function insetTowardCentroid(pts: XZ[], dist: number): XZ[] {
  let cx = 0;
  let cz = 0;
  for (const [x, z] of pts) {
    cx += x;
    cz += z;
  }
  cx /= pts.length;
  cz /= pts.length;
  return pts.map(([x, z]) => {
    const dx = cx - x;
    const dz = cz - z;
    const len = Math.hypot(dx, dz) || 1;
    return [x + (dx / len) * dist, z + (dz / len) * dist];
  });
}

function renamePlan(levelId: string): void {
  const view = (apexGetScene().views ?? []).find((v) => planLevelId(v.kind) === levelId);
  if (view) apexRenameView(view.id, `${LEVEL} — Plan`);
}

export function buildParkSampleProject(): SceneDto {
  apexNewProject();
  const scene = apexGetScene();
  const levelId = scene.active_level_id ?? scene.levels[0]?.id;
  if (!levelId) return scene;
  apexRenameLevel(levelId, LEVEL);
  renamePlan(levelId);

  const rim = RIM.map(([x, z]) => [x, z] as XZ);
  const terrainId = ring("apex.terrain", rim, {
    bottom_offset: 0.12,
    elevation: 0,
    contour_interval: 0.5,
    major_contour_interval: 2,
    smooth: true,
  });
  apexSetSlabShape(terrainId, {
    z: RIM.map((p) => p[2]),
    points: RELIEF.map(([x, z, h]) => [x, z, h]),
    creases: [],
  });

  ring("apex.site_surface", insetTowardCentroid(rim, 1.6), {
    thickness: 0.02,
    surface_kind: "lawn",
    placement_mode: "draped",
  });
  ring("apex.site_surface", ribbon(PROMENADE, 1.35), {
    thickness: 0.04,
    surface_kind: "path",
    placement_mode: "draped",
  });
  ring("apex.site_surface", ribbon(SIDE, 0.72), {
    thickness: 0.035,
    surface_kind: "path",
    placement_mode: "draped",
  });
  ring(
    "apex.site_surface",
    [
      [-7.4, -14.6],
      [5.4, -14.6],
      [5.4, -9.0],
      [-7.4, -9.0],
    ],
    { thickness: 0.05, surface_kind: "paved", placement_mode: "flat" },
  );
  ring(
    "apex.site_surface",
    [
      [-20.2, 11.2],
      [-16.4, 11.6],
      [-16.2, 14.8],
      [-19.8, 15.0],
    ],
    { thickness: 0.04, surface_kind: "gravel", placement_mode: "draped" },
  );
  // Curb around the plaza, open on the north where the path leaves.
  ring(
    "apex.site_line",
    [
      [-7.9, -9.3],
      [-7.9, -15.1],
      [5.9, -15.1],
      [5.9, -9.3],
    ],
    { species: "apex.site_line.curb" },
  );

  // Plaza: benches face the open centre. A table and a bin at the edges.
  const plaza: Array<[number, number, number, number, Record<string, ParamValue>]> = [
    [-2.2, -13.7, 0, 1, { length: 1.8 }],
    [2.4, -13.7, 0, 1, { length: 1.8 }],
    [-6.3, -11.8, 1, 0, { length: 1.6 }],
    [4.4, -11.8, -1, 0, { length: 1.6 }],
    [-2.2, -9.7, 0, -1, { species: "apex.bench.backless", length: 1.6 }],
  ];
  for (const [x, z, fx, fz, params] of plaza) {
    point("apex.bench", x, z, faceYaw(fx, fz), params);
  }
  point("apex.bench", -4.6, -12.4, faceYaw(1, 0), { species: "apex.bench.table" });
  point("apex.bench", 4.6, -13.4, 0, { species: "apex.bench.bin" });

  // Benches along the promenade, turned toward the path.
  const along: Array<[number, number, number, number]> = [
    [-2.6, -6.2, 1.0, 0.2],
    [3.6, -0.2, -1, 0.15],
    [-4.0, 5.2, 1, -0.1],
    [3.8, 10.6, -1, 0.05],
    [-2.6, 15.2, 1, -0.2],
    [2.2, 18.6, -0.4, -1],
  ];
  for (const [x, z, fx, fz] of along) {
    point("apex.bench", x, z, faceYaw(fx, fz), { length: 1.8 });
  }
  // Two seats on the gravel pocket, looking down the valley.
  point("apex.bench", -18.6, 12.2, faceYaw(0.6, -1), { length: 1.6 });
  point("apex.bench", -17.4, 14.0, faceYaw(0.2, -1), { species: "apex.bench.backless", length: 1.5 });

  // Pole lights beside the promenade. The head (local +x) reaches over the path.
  const poles: Array<[number, number, number, number, number]> = [
    [2.2, -11.6, -1, 0, 4.6],
    [-3.4, -5.6, 1, -0.3, 4.5],
    [4.2, -0.8, -1, 0.2, 4.4],
    [-4.4, 5.4, 1, 0, 4.6],
    [4.4, 10.2, -1, 0.1, 4.5],
    [-3.0, 15.4, 1, -0.2, 4.3],
    [2.6, 18.8, -0.3, -1, 4.2],
  ];
  for (const [x, z, dx, dz, height] of poles) {
    point("apex.light", x, z, armYaw(dx, dz), { species: "apex.light.pole", height });
  }

  const bollards: XZ[] = [
    [-6.2, 5.6],
    [-10.4, 7.4],
    [-14.6, 10.2],
    [-18.4, 13.2],
    [1.2, -10.2],
  ];
  for (const [x, z] of bollards) {
    point("apex.light", x, z, 0, { species: "apex.light.bollard" });
  }
  const grounds: XZ[] = [
    [-5.4, -13.2],
    [3.6, -13.2],
    [-5.2, -10.2],
    [3.4, -10.2],
    [-0.2, -11.8],
  ];
  for (const [x, z] of grounds) {
    point("apex.light", x, z, 0, { species: "apex.light.ground" });
  }

  const deciduous: Array<[number, number, number, number]> = [
    [-14, 3.2, 6.4, 4.6],
    [14.5, 5.5, 7.1, 5.2],
    [-18.5, -3, 5.6, 4.1],
    [18.2, -5, 6.2, 4.5],
    [9.5, 12.5, 6.8, 5.0],
    [-10, 9.5, 5.4, 4.2],
    [6, -4, 6.0, 4.4],
  ];
  for (const [x, z, height, canopy] of deciduous) {
    point("apex.tree", x, z, 0, { species: "apex.tree.deciduous", height, canopy });
  }
  const conifers: Array<[number, number, number]> = [
    [-8, 22, 8.6],
    [5, 22.2, 9.2],
    [-20, 16, 7.6],
    [12, 18.5, 8.2],
  ];
  for (const [x, z, height] of conifers) {
    point("apex.tree", x, z, 0, { species: "apex.tree.conifer", height });
  }
  const ornamentals: XZ[] = [
    [-4.2, -6.4],
    [3.2, -5.2],
    [0.8, 2.4],
  ];
  for (const [x, z] of ornamentals) {
    point("apex.tree", x, z, 0, { species: "apex.tree.ornamental" });
  }

  return apexSelectElement(null);
}
