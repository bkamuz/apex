/**
 * Camera-gizmo layout. World is Y-up, X right, Z depth (front = +Z), the same
 * axes as the Luch widget. Letters follow Luch: X on ±X, Y on ±Z (letter on
 * back), Z on ±Y (letter on top). Positions come from the inverse of the
 * orbit camera's lookAt basis (see eyeDirFromYawPitch).
 */
import { lerp, lerpAngle, yawPitchFromEyeDir, type YawPitch } from './viewCube';

export const GIZMO_CENTER = 48;
/** Camera-space depth of a far axis tip about 23° from the line of sight. */
export const GIZMO_FAR_AXIS_CUTOFF = -0.92;
export const SNAP_DURATION_MS = 225;

/**
 * Active-handle threshold. Luch uses `z > 1 - 1e-8`. Orbit pitch stops
 * 0.01 rad short of ±π/2, so a top or bottom snap only reaches
 * sin(PITCH_LIMIT) ≈ 1 - 5e-5. cos(0.015) still means "looking along this
 * direction" and includes that clamped snap.
 */
export const GIZMO_PRESSED_Z = Math.cos(0.015);

export type GizmoAxis = 'x' | 'y' | 'z';
export type GizmoKind = 'positive' | 'opposite' | 'corner';

export interface GizmoHandle {
  id: string;
  direction: readonly [number, number, number];
  kind: GizmoKind;
  /** Colour class. Corners stay mute. */
  axis: GizmoAxis | null;
  letter: string;
  labelKey: string;
  corner: { x: -1 | 1; y: -1 | 1; z: -1 | 1 } | null;
}

const AXIS_SPECS: readonly {
  direction: readonly [number, number, number];
  axis: GizmoAxis;
  labelKey: string;
}[] = [
  { direction: [1, 0, 0], axis: 'x', labelKey: 'camera.right' },
  { direction: [-1, 0, 0], axis: 'x', labelKey: 'camera.left' },
  { direction: [0, 0, -1], axis: 'y', labelKey: 'camera.back' },
  { direction: [0, 0, 1], axis: 'y', labelKey: 'camera.front' },
  { direction: [0, 1, 0], axis: 'z', labelKey: 'camera.topHint' },
  { direction: [0, -1, 0], axis: 'z', labelKey: 'camera.bottom' },
];

function unit(x: number, y: number, z: number): readonly [number, number, number] {
  const len = Math.hypot(x, y, z) || 1;
  return [x / len, y / len, z / len];
}

function signTag(n: -1 | 1): 'n' | 'p' {
  return n > 0 ? 'p' : 'n';
}

function buildHandles(): readonly GizmoHandle[] {
  const axes: GizmoHandle[] = AXIS_SPECS.map((spec, index) => {
    const positive = index % 2 === 0;
    return {
      id: positive ? `gizmo-axis-${spec.axis}` : `gizmo-axis-${spec.axis}-neg`,
      direction: spec.direction,
      kind: positive ? 'positive' : 'opposite',
      axis: spec.axis,
      letter: positive ? spec.axis.toUpperCase() : '',
      labelKey: spec.labelKey,
      corner: null,
    };
  });
  const corners: GizmoHandle[] = [];
  for (const x of [-1, 1] as const) {
    for (const y of [-1, 1] as const) {
      for (const z of [-1, 1] as const) {
        corners.push({
          id: `gizmo-corner-${signTag(x)}-${signTag(y)}-${signTag(z)}`,
          direction: unit(x, y, z),
          kind: 'corner',
          axis: null,
          letter: '',
          labelKey: 'camera.corner',
          corner: { x, y, z },
        });
      }
    }
  }
  return [...axes, ...corners];
}

export const GIZMO_HANDLES: readonly GizmoHandle[] = buildHandles();

export interface CameraBasis {
  x: readonly [number, number, number];
  y: readonly [number, number, number];
  z: readonly [number, number, number];
}

/** Columns of the camera rotation: world directions of camera +X, +Y, +Z (Z = eye dir). */
export function cameraBasis(yaw: number, pitch: number): CameraBasis {
  const sy = Math.sin(yaw);
  const cy = Math.cos(yaw);
  const sp = Math.sin(pitch);
  const cp = Math.cos(pitch);
  return {
    x: [cy, 0, -sy],
    y: [-sp * sy, cp, -sp * cy],
    z: [sy * cp, sp, cy * cp],
  };
}

function dot(a: readonly [number, number, number], b: readonly [number, number, number]): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

/** World direction → camera space (inverse of the orbit quaternion). */
export function worldToCamera(
  direction: readonly [number, number, number],
  yaw: number,
  pitch: number,
): [number, number, number] {
  const dir = unit(direction[0], direction[1], direction[2]);
  const basis = cameraBasis(yaw, pitch);
  return [dot(dir, basis.x), dot(dir, basis.y), dot(dir, basis.z)];
}

export interface HandlePose {
  hidden: boolean;
  x: number;
  y: number;
  z: number;
  zIndex: number;
  pressed: boolean;
  far: boolean;
  /** Line tip for a positive axis; null for dots and corners. */
  line: { x2: number; y2: number } | null;
}

export function poseHandle(
  direction: readonly [number, number, number],
  yaw: number,
  pitch: number,
  kind: GizmoKind,
): HandlePose {
  const axis = worldToCamera(direction, yaw, pitch);
  const hidden = kind !== 'corner' && axis[2] <= GIZMO_FAR_AXIS_CUTOFF;
  const radius = kind === 'corner' ? 42 + 11 * axis[2] : kind === 'positive' ? 33 : 26;
  const x = GIZMO_CENTER + radius * axis[0];
  const y = GIZMO_CENTER - radius * axis[1];
  return {
    hidden,
    x,
    y,
    z: axis[2],
    zIndex: Math.round(101 + 100 * axis[2]),
    pressed: axis[2] > GIZMO_PRESSED_Z,
    far: kind === 'corner' && axis[2] < 0,
    line: kind === 'positive' ? { x2: x, y2: y } : null,
  };
}

/** Snap target. Keeps the caller's orbit distance; pitch stays inside PITCH_LIMIT. */
export function snapYawPitch(direction: readonly [number, number, number]): YawPitch {
  return yawPitchFromEyeDir(direction[0], direction[1], direction[2]);
}

/** Cubic smoothstep, horizontal tangents at both ends (Luch snap ease). */
export function smoothstep(progress: number): number {
  const t = Math.max(0, Math.min(1, progress));
  return t * t * (3 - 2 * t);
}

export function stepSnapPose(from: YawPitch, to: YawPitch, progress: number): YawPitch {
  const eased = smoothstep(progress);
  return {
    yaw: lerpAngle(from.yaw, to.yaw, eased),
    pitch: lerp(from.pitch, to.pitch, eased),
  };
}

export interface GizmoBox {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/**
 * CSS `bottom`. When the gizmo would cover the mobile menu button, sit one gap above it.
 */
export function gizmoBottomPx(
  hostBottom: number,
  gizmoLeft: number,
  gizmoRight: number,
  fab: { top: number; left: number; right: number } | null,
  gap = 12,
): number {
  if (!fab) return gap;
  const overlapX = gizmoLeft < fab.right && gizmoRight > fab.left;
  if (!overlapX) return gap;
  return Math.max(gap, hostBottom - fab.top + gap);
}

function boxAt(
  host: GizmoBox,
  size: { width: number; height: number },
  right: number,
  bottom: number,
): GizmoBox {
  const gizmoRight = host.right - right;
  const gizmoBottom = host.bottom - bottom;
  return {
    left: gizmoRight - size.width,
    top: gizmoBottom - size.height,
    right: gizmoRight,
    bottom: gizmoBottom,
  };
}

function intersects(a: GizmoBox, b: GizmoBox): boolean {
  return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
}

function fitsHost(host: GizmoBox, box: GizmoBox): boolean {
  return box.top >= host.top - 1 && box.left >= host.left - 1 && box.right <= host.right + 1 && box.bottom <= host.bottom + 1;
}

/**
 * Screen anchor for the camera gizmo.
 *
 * Prefer `gap` from the host's right and bottom edges, which keeps it above
 * the status bar and inside the canvas (clear of Properties). Bottom chrome
 * that covers that corner — the mobile menu button, the status bar when it
 * overlaps the canvas, and the tool panel once it sits on the bottom — lifts
 * the gizmo by `gap` instead of sliding it left. Left of the panel is only a
 * fallback when the panel fills the right side and there is no room above it.
 */
export function placeCameraGizmo(
  host: GizmoBox,
  size: { width: number; height: number },
  panel: GizmoBox | null,
  fab: { top: number; left: number; right: number } | null,
  gap = 12,
  status: GizmoBox | null = null,
): { right: number; bottom: number } {
  const bars = [panel, status].filter((bar): bar is GizmoBox => bar != null);

  const solve = (right: number) => {
    let bottom = gap;
    let box = boxAt(host, size, right, bottom);
    const fabBottom = gizmoBottomPx(host.bottom, box.left, box.right, fab, gap);
    if (fabBottom > bottom) {
      const lifted = boxAt(host, size, right, fabBottom);
      if (fitsHost(host, lifted)) {
        bottom = fabBottom;
        box = lifted;
      }
    }
    for (let pass = 0; pass < bars.length; pass += 1) {
      let progressed = false;
      for (const bar of bars) {
        if (!intersects(box, bar)) continue;
        const liftedBottom = host.bottom - bar.top + gap;
        if (liftedBottom <= bottom) continue;
        const lifted = boxAt(host, size, right, liftedBottom);
        if (!fitsHost(host, lifted) || intersects(lifted, bar)) continue;
        bottom = liftedBottom;
        box = lifted;
        progressed = true;
      }
      if (!progressed) break;
    }
    return { right, bottom };
  };

  const atEdge = solve(gap);
  if (!panel || !intersects(boxAt(host, size, atEdge.right, atEdge.bottom), panel)) return atEdge;

  const overlap = host.right - panel.left;
  if (overlap <= 0) return atEdge;
  const stepped = solve(overlap + gap);
  const steppedBox = boxAt(host, size, stepped.right, stepped.bottom);
  if (fitsHost(host, steppedBox) && !intersects(steppedBox, panel)) return stepped;
  return atEdge;
}
