/** Yaw/pitch helpers for the Y-up orbit camera. The view cube widget is gone; the camera gizmo still snaps through these. */

export const VIEW_CUBE_PITCH_LIMIT = Math.PI / 2 - 0.01;

export interface YawPitch {
  yaw: number;
  pitch: number;
}

/** Eye offset direction matching ViewportRenderer.eyePosition (target → eye). */
export function eyeDirFromYawPitch(yaw: number, pitch: number): [number, number, number] {
  const cp = Math.cos(pitch);
  return [Math.sin(yaw) * cp, Math.sin(pitch), Math.cos(yaw) * cp];
}

/** Yaw/pitch that looks back along `(dx, dy, dz)`, clamped to the orbit pitch limit. */
export function yawPitchFromEyeDir(dx: number, dy: number, dz: number): YawPitch {
  const len = Math.hypot(dx, dy, dz) || 1;
  const x = dx / len;
  const y = dy / len;
  const z = dz / len;
  const pitch = Math.max(
    -VIEW_CUBE_PITCH_LIMIT,
    Math.min(VIEW_CUBE_PITCH_LIMIT, Math.asin(Math.max(-1, Math.min(1, y)))),
  );
  const yaw = Math.atan2(x, z);
  return { yaw, pitch };
}

/** Shortest-path lerp for yaw across ±π. */
export function lerpAngle(from: number, to: number, t: number): number {
  let delta = to - from;
  while (delta > Math.PI) delta -= Math.PI * 2;
  while (delta < -Math.PI) delta += Math.PI * 2;
  return from + delta * t;
}

export function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}
