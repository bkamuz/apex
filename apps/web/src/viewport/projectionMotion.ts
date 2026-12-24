/**
 * Dolly zoom between orthographic and perspective, matching Luch's View3D.
 *
 * The picture of the plane through the orbit target stays the same size.
 * Toward ortho the eye backs away while the field narrows to 1°, so the
 * perspective flattens; the true ortho camera takes over at the end. Back
 * the other way the field widens and the eye comes closer. Apex stores one
 * distance for both modes (ortho half-extents are that distance at
 * CAMERA_FOVY), so the resting distance does not change — only the eye
 * distance and the field used to draw the in-between frames.
 */
import { CAMERA_FOVY } from './fitView';

export type ProjectionMode = 'perspective' | 'orthographic';

/** Same 0.4 s as the projection-button icon. */
export const PROJECTION_DURATION_MS = 400;
/** Narrowest field of the dolly, radians. The picture is nearly orthographic. */
export const PROJECTION_MIN_FOVY = (1 * Math.PI) / 180;
/** CSS cubic-bezier(0.42, 0, 0.58, 1), the icon's SMIL spline. */
export const PROJECTION_EASE = { x1: 0.42, y1: 0, x2: 0.58, y2: 1 } as const;
export const PROJECTION_EASE_SPLINE = `${PROJECTION_EASE.x1} ${PROJECTION_EASE.y1} ${PROJECTION_EASE.x2} ${PROJECTION_EASE.y2}`;

export interface ProjectionMotion {
  toOrtho: boolean;
  startedAt: number;
  /** Full vertical world size of the target plane. Constant for the whole dolly. */
  height: number;
  /** Resting perspective field (radians). Both ends of the switch draw at this. */
  fov: number;
}

export interface ProjectionStep {
  /** True at the end, and immediately when reduced motion cuts the tween. */
  done: boolean;
  /**
   * While the dolly plays this is perspective. When done it is the real mode
   * (orthographic or perspective) at the resting field.
   */
  projection: ProjectionMode;
  /** Eye distance along the view axis. When done, the stored resting distance. */
  distance: number;
  fov: number;
}

export interface ProjectionSwitch {
  /** Mode to store. A running dolly keeps drawing with a perspective camera. */
  projection: ProjectionMode;
  motion: ProjectionMotion | null;
}

interface SwitchOptions {
  animate: boolean;
  reducedMotion: boolean;
  hasViewport: boolean;
  fovy?: number;
}

function clamp01(v: number): number {
  if (v <= 0) return 0;
  if (v >= 1) return 1;
  return v;
}

/** CSS cubic-bezier easing: y for the time fraction x. */
export function projectionEase(x: number): number {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  const { x1, y1, x2, y2 } = PROJECTION_EASE;
  const at = (a: number, b: number, s: number): number =>
    3 * a * s * (1 - s) ** 2 + 3 * b * s * s * (1 - s) + s ** 3;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    if (at(x1, x2, mid) < x) lo = mid;
    else hi = mid;
  }
  return at(y1, y2, (lo + hi) / 2);
}

export function prefersReducedMotion(): boolean {
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/** Full vertical size of the target plane at `distance` for a perspective field. */
export function targetPlaneHeight(distance: number, fovy = CAMERA_FOVY): number {
  const d = Number.isFinite(distance) ? Math.max(distance, 1e-6) : 1e-6;
  return 2 * d * Math.tan(fovy / 2);
}

/**
 * tan(fov/2) along the dolly. `narrow` 0 is the resting field, 1 is the 1° field.
 * Geometric in the slope, so the target-plane height stays constant as the eye moves.
 */
export function projectionSlope(restFov: number, narrow: number, minFov = PROJECTION_MIN_FOVY): number {
  const wide = Math.tan(restFov / 2);
  const thin = Math.tan(minFov / 2);
  if (!(wide > 0)) return thin;
  return wide * (thin / wide) ** clamp01(narrow);
}

/** One dolly frame. `distance * tan(fov/2)` equals `height / 2`. */
export function dollyFrame(
  height: number,
  restFov: number,
  narrow: number,
  minFov = PROJECTION_MIN_FOVY,
): { distance: number; fov: number } {
  const slope = projectionSlope(restFov, narrow, minFov);
  const safe = slope > 1e-8 ? slope : 1e-8;
  return { distance: height / (2 * safe), fov: 2 * Math.atan(safe) };
}

/** Resting distance that draws `height` at the resting field (ortho and perspective). */
export function restingDistance(height: number, fov: number): number {
  const slope = Math.tan(fov / 2);
  if (!(slope > 0)) return height;
  return height / (2 * slope);
}

/**
 * Keep the dolly's target-plane size in step with a wheel or pinch zoom.
 * `before` / `after` are the stored camera distances.
 */
export function scaledProjectionHeight(height: number, before: number, after: number): number {
  if (!(before > 0) || !Number.isFinite(after)) return height;
  return height * (after / before);
}

/**
 * Begin a user switch. Reduced motion, a missing viewport, or `animate: false`
 * (saved views, tab restore) cut straight to the requested mode.
 * Call after finishing any dolly already in flight, passing the mode that finish left.
 */
export function startProjectionSwitch(
  from: ProjectionMode,
  to: ProjectionMode,
  distance: number,
  now: number,
  options: SwitchOptions,
): ProjectionSwitch {
  if (from === to) return { projection: from, motion: null };
  if (!options.animate || options.reducedMotion || !options.hasViewport) {
    return { projection: to, motion: null };
  }
  const fov = options.fovy ?? CAMERA_FOVY;
  return {
    projection: 'perspective',
    motion: {
      toOrtho: to === 'orthographic',
      startedAt: now,
      height: targetPlaneHeight(distance, fov),
      fov,
    },
  };
}

/** One frame of a running dolly. `reducedMotion` jumps to the settled camera. */
export function stepProjectionMotion(
  motion: ProjectionMotion,
  now: number,
  reducedMotion = false,
): ProjectionStep {
  const distance = restingDistance(motion.height, motion.fov);
  const settled: ProjectionStep = {
    done: true,
    projection: motion.toOrtho ? 'orthographic' : 'perspective',
    distance,
    fov: motion.fov,
  };
  if (reducedMotion) return settled;
  const span = PROJECTION_DURATION_MS > 0 ? PROJECTION_DURATION_MS : 1;
  const progress = clamp01((now - motion.startedAt) / span);
  if (progress >= 1) return settled;
  const eased = projectionEase(progress);
  const narrow = motion.toOrtho ? eased : 1 - eased;
  const frame = dollyFrame(motion.height, motion.fov, narrow);
  return { done: false, projection: 'perspective', distance: frame.distance, fov: frame.fov };
}
