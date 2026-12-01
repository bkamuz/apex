import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  GIZMO_CENTER,
  GIZMO_FAR_AXIS_CUTOFF,
  GIZMO_HANDLES,
  GIZMO_PRESSED_Z,
  cameraBasis,
  gizmoBottomPx,
  placeCameraGizmo,
  poseHandle,
  smoothstep,
  snapYawPitch,
  stepSnapPose,
  worldToCamera,
} from '../src/viewport/cameraGizmo.ts';
import { eyeDirFromYawPitch, VIEW_CUBE_PITCH_LIMIT } from '../src/viewport/viewCube.ts';
import { projectionIcon } from '../src/ui/projectionIcon.ts';

const handle = (id: string) => {
  const found = GIZMO_HANDLES.find((item) => item.id === id);
  assert.ok(found, id);
  return found;
};

test('eye direction is camera +Z for the orbit basis', () => {
  for (let yaw = -3; yaw < 3; yaw += 0.35) {
    for (let pitch = -1.4; pitch <= 1.4; pitch += 0.2) {
      const eye = eyeDirFromYawPitch(yaw, pitch);
      const cam = worldToCamera(eye, yaw, pitch);
      assert.ok(Math.abs(cam[0]) < 1e-6 && Math.abs(cam[1]) < 1e-6 && Math.abs(cam[2] - 1) < 1e-6, `${yaw} ${pitch}`);
    }
  }
});

test('front view lays X to the right and Y up, and hides the back letter', () => {
  const x = poseHandle(handle('gizmo-axis-x').direction, 0, 0, 'positive');
  assert.equal(x.hidden, false);
  assert.equal(x.pressed, false);
  assert.ok(Math.abs(x.x - (GIZMO_CENTER + 33)) < 1e-9);
  assert.ok(Math.abs(x.y - GIZMO_CENTER) < 1e-9);
  assert.ok(x.line);

  const top = poseHandle(handle('gizmo-axis-z').direction, 0, 0, 'positive');
  assert.ok(Math.abs(top.y - (GIZMO_CENTER - 33)) < 1e-9);
  assert.equal(top.hidden, false);

  const back = poseHandle(handle('gizmo-axis-y').direction, 0, 0, 'positive');
  assert.equal(back.hidden, true);
  assert.ok(back.z <= GIZMO_FAR_AXIS_CUTOFF);

  const front = poseHandle(handle('gizmo-axis-y-neg').direction, 0, 0, 'opposite');
  assert.equal(front.hidden, false);
  assert.equal(front.pressed, true);
  assert.equal(front.line, null);
  assert.ok(Math.abs(front.x - GIZMO_CENTER) < 1e-9);
});

test('axis and corner snaps match yaw/pitch, including the pitch clamp', () => {
  const right = snapYawPitch([1, 0, 0]);
  assert.ok(Math.abs(right.yaw - Math.PI / 2) < 1e-9);
  assert.ok(Math.abs(right.pitch) < 1e-9);

  const left = snapYawPitch([-1, 0, 0]);
  assert.ok(Math.abs(left.yaw + Math.PI / 2) < 1e-9);

  const back = snapYawPitch([0, 0, -1]);
  assert.ok(Math.abs(Math.abs(back.yaw) - Math.PI) < 1e-9);
  assert.ok(Math.abs(back.pitch) < 1e-9);

  const top = snapYawPitch([0, 1, 0]);
  assert.equal(top.pitch, VIEW_CUBE_PITCH_LIMIT);
  assert.equal(top.yaw, 0);
  const topPose = poseHandle([0, 1, 0], top.yaw, top.pitch, 'positive');
  assert.equal(topPose.pressed, true);
  assert.ok(topPose.z > GIZMO_PRESSED_Z);
  assert.ok(topPose.z < 1 - 1e-8);

  const bottom = snapYawPitch([0, -1, 0]);
  assert.equal(bottom.pitch, -VIEW_CUBE_PITCH_LIMIT);

  const corner = snapYawPitch([1, 1, 1]);
  assert.ok(Math.abs(corner.yaw - Math.PI / 4) < 1e-9);
  assert.ok(Math.abs(corner.pitch - Math.asin(1 / Math.sqrt(3))) < 1e-9);
  const cornerPose = poseHandle(handle('gizmo-corner-p-p-p').direction, corner.yaw, corner.pitch, 'corner');
  assert.equal(cornerPose.pressed, true);
  assert.equal(cornerPose.hidden, false);
});

test('corner radius uses camera depth and far corners are flagged', () => {
  const near = poseHandle([1, 1, 1], 0, 0, 'corner');
  const far = poseHandle([-1, -1, -1], 0, 0, 'corner');
  assert.equal(near.far, false);
  assert.equal(far.far, true);
  assert.ok(near.z > 0 && far.z < 0);
  const basis = cameraBasis(0, 0);
  assert.ok(Math.abs(basis.x[0] - 1) < 1e-12 && Math.abs(basis.x[1]) < 1e-12 && Math.abs(basis.x[2]) < 1e-12);
  assert.ok(Math.abs(basis.y[0]) < 1e-12 && Math.abs(basis.y[1] - 1) < 1e-12 && Math.abs(basis.y[2]) < 1e-12);
  assert.ok(Math.abs(basis.z[0]) < 1e-12 && Math.abs(basis.z[1]) < 1e-12 && Math.abs(basis.z[2] - 1) < 1e-12);
});

test('snap ease is smoothstep and takes the short yaw path', () => {
  assert.equal(smoothstep(0), 0);
  assert.equal(smoothstep(1), 1);
  assert.equal(smoothstep(0.5), 0.5);
  const end = stepSnapPose({ yaw: 0.2, pitch: -0.3 }, { yaw: 1.2, pitch: 0.4 }, 1);
  assert.ok(Math.abs(end.yaw - 1.2) < 1e-9);
  assert.ok(Math.abs(end.pitch - 0.4) < 1e-9);
  const mid = stepSnapPose({ yaw: 3, pitch: 0 }, { yaw: -3, pitch: 0 }, 0.5);
  const delta = -3 - 3;
  const wrapped = delta + Math.PI * 2;
  assert.ok(Math.abs(mid.yaw - (3 + wrapped * 0.5)) < 1e-9);
});

test('gizmo stays on the canvas corner and lifts above bottom chrome', () => {
  assert.equal(gizmoBottomPx(800, 100, 196, null), 12);
  assert.equal(gizmoBottomPx(800, 700, 796, { top: 740, left: 720, right: 790 }), 72);
  assert.equal(gizmoBottomPx(800, 100, 196, { top: 740, left: 720, right: 790 }), 12);

  const host = { left: 0, top: 0, right: 1000, bottom: 800 };
  const size = { width: 96, height: 128 };
  const topPanel = { left: 884, top: 42, right: 988, bottom: 400 };
  assert.deepEqual(placeCameraGizmo(host, size, topPanel, null), { right: 12, bottom: 12 });
  assert.deepEqual(placeCameraGizmo(host, size, null, null), { right: 12, bottom: 12 });

  // Tool panel anchored to the bottom of the canvas: stay on the right, sit just above it.
  const bottomPanel = { left: 12, top: 700, right: 988, bottom: 788 };
  assert.deepEqual(placeCameraGizmo(host, size, bottomPanel, null), { right: 12, bottom: 112 });
  const bottomRail = { left: 880, top: 480, right: 988, bottom: 788 };
  assert.deepEqual(placeCameraGizmo(host, size, bottomRail, null), { right: 12, bottom: 332 });

  // A rail that fills the right side leaves no room above, so step left of it.
  assert.deepEqual(placeCameraGizmo(host, size, { ...topPanel, bottom: 790 }, null), {
    right: 128,
    bottom: 12,
  });

  const fab = { top: 740, left: 900, right: 990 };
  assert.deepEqual(placeCameraGizmo(host, size, topPanel, fab), { right: 12, bottom: 72 });
  assert.deepEqual(placeCameraGizmo(host, size, bottomPanel, fab), { right: 12, bottom: 112 });

  const status = { left: 0, top: 780, right: 1000, bottom: 820 };
  assert.deepEqual(placeCameraGizmo(host, size, null, null, 12, status), { right: 12, bottom: 32 });
  const clearStatus = { left: 0, top: 800, right: 1000, bottom: 826 };
  assert.deepEqual(placeCameraGizmo(host, size, topPanel, null, 12, clearStatus), { right: 12, bottom: 12 });
});

test('projection icon shows the current view and morphs on a switch', () => {
  const rest = projectionIcon(true, false);
  assert.match(rest, /class="projection-icon at-rest"/);
  assert.match(rest, /M3\.5 44\.5/);
  assert.match(rest, /<animate /);
  const live = projectionIcon(false, true);
  assert.match(live, /class="projection-icon"/);
  assert.equal(live.includes('at-rest'), false);
  assert.match(live, /values="[^"]*M5\.68 37\.27/);
});

test('gizmo letters follow the Luch axis map', () => {
  assert.equal(handle('gizmo-axis-x').letter, 'X');
  assert.equal(handle('gizmo-axis-y').letter, 'Y');
  assert.deepEqual(handle('gizmo-axis-y').direction, [0, 0, -1]);
  assert.equal(handle('gizmo-axis-z').letter, 'Z');
  assert.deepEqual(handle('gizmo-axis-z').direction, [0, 1, 0]);
  assert.equal(handle('gizmo-axis-x-neg').letter, '');
  assert.equal(GIZMO_HANDLES.filter((item) => item.kind === 'corner').length, 8);
});
