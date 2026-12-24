import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CAMERA_FOVY } from '../src/viewport/fitView.ts';
import { projectionIcon } from '../src/ui/projectionIcon.ts';
import {
  PROJECTION_DURATION_MS,
  PROJECTION_EASE_SPLINE,
  PROJECTION_MIN_FOVY,
  dollyFrame,
  projectionEase,
  restingDistance,
  scaledProjectionHeight,
  startProjectionSwitch,
  stepProjectionMotion,
  targetPlaneHeight,
  type ProjectionMotion,
} from '../src/viewport/projectionMotion.ts';

const live = { animate: true, reducedMotion: false, hasViewport: true };

function approx(actual: number, expected: number, eps = 1e-6): void {
  assert.ok(Math.abs(actual - expected) <= eps, `${actual} !~ ${expected}`);
}

function planeHalf(distance: number, fov: number): number {
  return distance * Math.tan(fov / 2);
}

test('target-plane framing stays constant through the dolly', () => {
  for (const distance of [0.01, 0.35, 4, 18, 80]) {
    const height = targetPlaneHeight(distance);
    const half = height / 2;
    approx(planeHalf(distance, CAMERA_FOVY), half);
    for (let narrow = 0; narrow <= 1.0001; narrow += 0.05) {
      const frame = dollyFrame(height, CAMERA_FOVY, narrow);
      approx(planeHalf(frame.distance, frame.fov), half, 1e-5);
    }
    const over = dollyFrame(height, CAMERA_FOVY, 2);
    const end = dollyFrame(height, CAMERA_FOVY, 1);
    approx(over.distance, end.distance);
    approx(over.fov, end.fov);
  }
});

test('dolly ends match the resting ortho and perspective cameras', () => {
  const distance = 22.5;
  const height = targetPlaneHeight(distance);
  const orthoHalf = distance * Math.tan(CAMERA_FOVY / 2);

  const wide = dollyFrame(height, CAMERA_FOVY, 0);
  approx(wide.distance, distance);
  approx(wide.fov, CAMERA_FOVY);
  approx(planeHalf(wide.distance, wide.fov), orthoHalf);

  const thin = dollyFrame(height, CAMERA_FOVY, 1);
  approx(thin.fov, PROJECTION_MIN_FOVY, 1e-9);
  approx(planeHalf(thin.distance, thin.fov), orthoHalf, 1e-5);
  assert.ok(thin.distance > distance * 40);

  const toOrtho = startProjectionSwitch('perspective', 'orthographic', distance, 0, live);
  assert.equal(toOrtho.projection, 'perspective');
  assert.equal(toOrtho.motion?.toOrtho, true);
  const orthoEnd = stepProjectionMotion(toOrtho.motion as ProjectionMotion, PROJECTION_DURATION_MS, false);
  assert.equal(orthoEnd.done, true);
  assert.equal(orthoEnd.projection, 'orthographic');
  assert.equal(orthoEnd.fov, CAMERA_FOVY);
  approx(orthoEnd.distance, distance);
  approx(orthoEnd.distance * Math.tan(CAMERA_FOVY / 2), orthoHalf);

  const toPersp = startProjectionSwitch('orthographic', 'perspective', distance, 5_000, live);
  assert.equal(toPersp.motion?.toOrtho, false);
  const opened = stepProjectionMotion(toPersp.motion as ProjectionMotion, 5_000, false);
  assert.equal(opened.done, false);
  assert.equal(opened.projection, 'perspective');
  approx(opened.fov, PROJECTION_MIN_FOVY, 1e-6);
  approx(planeHalf(opened.distance, opened.fov), orthoHalf, 1e-5);
  const perspEnd = stepProjectionMotion(toPersp.motion as ProjectionMotion, 5_000 + PROJECTION_DURATION_MS, false);
  assert.equal(perspEnd.done, true);
  assert.equal(perspEnd.projection, 'perspective');
  assert.equal(perspEnd.fov, CAMERA_FOVY);
  approx(perspEnd.distance, distance);
  approx(restingDistance(height, CAMERA_FOVY), distance);
});

test('reduced motion and a missing viewport cut to the settled camera', () => {
  const distance = 18;
  const reduced = startProjectionSwitch('perspective', 'orthographic', distance, 100, {
    animate: true,
    reducedMotion: true,
    hasViewport: true,
  });
  assert.equal(reduced.motion, null);
  assert.equal(reduced.projection, 'orthographic');

  const headless = startProjectionSwitch('orthographic', 'perspective', distance, 100, {
    animate: true,
    reducedMotion: false,
    hasViewport: false,
  });
  assert.equal(headless.motion, null);
  assert.equal(headless.projection, 'perspective');

  const savedView = startProjectionSwitch('orthographic', 'perspective', distance, 100, {
    animate: false,
    reducedMotion: false,
    hasViewport: true,
  });
  assert.equal(savedView.motion, null);
  assert.equal(savedView.projection, 'perspective');

  const started = startProjectionSwitch('perspective', 'orthographic', distance, 100, live);
  const cut = stepProjectionMotion(started.motion as ProjectionMotion, 100, true);
  assert.equal(cut.done, true);
  assert.equal(cut.projection, 'orthographic');
  assert.equal(cut.fov, CAMERA_FOVY);
  approx(cut.distance, distance);
});

test('a second switch finishes the first and leaves toward the new goal', () => {
  const distance = 16;
  const now = 2_000;
  const first = startProjectionSwitch('orthographic', 'perspective', distance, now, live);
  const mid = stepProjectionMotion(first.motion as ProjectionMotion, now + 140, false);
  assert.equal(mid.done, false);
  assert.equal(mid.projection, 'perspective');
  const half = targetPlaneHeight(distance) / 2;
  approx(planeHalf(mid.distance, mid.fov), half, 1e-5);
  assert.ok(mid.fov < CAMERA_FOVY - 0.05);
  assert.ok(mid.fov > PROJECTION_MIN_FOVY + 0.01);

  const finished = stepProjectionMotion(first.motion as ProjectionMotion, now + PROJECTION_DURATION_MS, false);
  assert.equal(finished.projection, 'perspective');
  approx(finished.distance, distance);

  const again = startProjectionSwitch('perspective', 'orthographic', finished.distance, now + 140, live);
  assert.equal(again.motion?.toOrtho, true);
  const restarted = stepProjectionMotion(again.motion as ProjectionMotion, now + 140, false);
  assert.equal(restarted.done, false);
  approx(planeHalf(restarted.distance, restarted.fov), half, 1e-5);
  approx(restarted.fov, CAMERA_FOVY, 1e-6);

  const same = startProjectionSwitch('orthographic', 'orthographic', distance, now, live);
  assert.equal(same.motion, null);
  assert.equal(same.projection, 'orthographic');
});

test('zoom scales the dolly with the resting distance so the end framing stays honest', () => {
  const before = 18;
  const after = 14.4;
  const started = startProjectionSwitch('perspective', 'orthographic', before, 0, live);
  const motion = started.motion as ProjectionMotion;
  const narrow = 0.35;
  const beforeFrame = dollyFrame(motion.height, motion.fov, narrow);
  motion.height = scaledProjectionHeight(motion.height, before, after);
  const afterFrame = dollyFrame(motion.height, motion.fov, narrow);
  approx(afterFrame.distance / beforeFrame.distance, after / before, 1e-6);
  approx(planeHalf(afterFrame.distance, afterFrame.fov), targetPlaneHeight(after) / 2, 1e-5);
  const ended = stepProjectionMotion(motion, PROJECTION_DURATION_MS, false);
  approx(ended.distance, after);
  approx(ended.distance * Math.tan(CAMERA_FOVY / 2), after * Math.tan(CAMERA_FOVY / 2));
});

test('ease matches the icon spline and sits at the ends', () => {
  assert.equal(projectionEase(0), 0);
  assert.equal(projectionEase(1), 1);
  approx(projectionEase(0.5), 0.5, 1e-3);
  assert.ok(projectionEase(0.2) < 0.2);
  assert.ok(projectionEase(0.8) > 0.8);
  assert.equal(PROJECTION_DURATION_MS, 400);
  assert.equal(PROJECTION_EASE_SPLINE, '0.42 0 0.58 1');
  const icon = projectionIcon(false, true);
  assert.match(icon, /dur="0.4s"/);
  assert.match(icon, /keySplines="0.42 0 0.58 1"/);
});
