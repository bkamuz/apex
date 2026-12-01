/**
 * Camera gizmo: hidden in plan, visible in 3D. Axis and corner clicks set
 * yaw/pitch. The active handle is aria-pressed. The projection button toggles
 * and morphs. Axis colours follow the light and dark tokens.
 */
import { chromium } from 'playwright';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const BASE = process.env.APEX_SMOKE_URL ?? 'http://localhost:5173/';
const OUT = process.env.APEX_GIZMO_OUT ?? '/opt/cursor/artifacts';
mkdirSync(OUT, { recursive: true });

const PITCH_LIMIT = Math.PI / 2 - 0.01;

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({ viewport: { width: 1400, height: 900 } });
await page.addInitScript(() => {
  localStorage.setItem('apex.locale', 'ru');
  localStorage.setItem('apex.theme', 'light');
});
await page.goto(BASE, { waitUntil: 'networkidle' });
await page.waitForSelector('canvas');
await page.waitForTimeout(800);

const failures = [];
function check(label, ok) {
  console.log(`${ok ? '  ok  ' : ' FAIL '}${label}`);
  if (!ok) failures.push(label);
}

function angClose(a, b, eps = 0.03) {
  let d = a - b;
  while (d > Math.PI) d -= Math.PI * 2;
  while (d < -Math.PI) d += Math.PI * 2;
  return Math.abs(d) < eps;
}

const getCamera = () => page.evaluate(() => window.__apexTest.getCamera());
const setCamera = (cam) => page.evaluate((c) => window.__apexTest.setCamera(c), cam);
const projection = () =>
  page.evaluate(() => document.querySelector('[data-testid="viewport-canvas"]')?.__apexRenderer?.getProjection?.() ?? null);

async function shot(name) {
  await page.screenshot({ path: path.join(OUT, name), fullPage: false });
}

async function open3d() {
  await page.getByTestId('view-3d').click();
  await page.waitForTimeout(250);
}

if (await page.getByTestId('load-sample-project').count()) {
  await page.evaluate(() => window.__apexTest.loadSampleProject());
  await page.waitForTimeout(400);
}

await page.getByTestId('view-plan').click();
await page.waitForTimeout(200);
check('hidden in plan', (await page.getByTestId('camera-gizmo').count()) === 0);
check('view-axon absent in plan', (await page.getByTestId('view-axon').count()) === 0);

await open3d();
const gizmo = page.getByTestId('camera-gizmo');
await gizmo.waitFor({ state: 'visible' });
check('visible in 3D', await gizmo.isVisible());
check('view-axon present once in 3D', (await page.getByTestId('view-axon').count()) === 1);
check('view-persp present once in 3D', (await page.getByTestId('view-persp').count()) === 1);
check('locale is Russian', (await page.getByTestId('status-language').innerText()).includes('RU'));
check('X handle is Latin', (await page.getByTestId('gizmo-axis-x').innerText()) === 'X');
check('right view label', (await page.getByTestId('gizmo-axis-x').getAttribute('aria-label')) === 'Вид справа');

const before = await getCamera();
await setCamera({ yaw: 0.4, pitch: 0.25, distance: before.distance, target: before.target });
await page.waitForTimeout(50);

async function clickHandle(id) {
  await page.getByTestId(id).click();
  await page.waitForFunction((handleId) => {
    const button = document.querySelector(`[data-testid="${handleId}"]`);
    return button?.getAttribute('aria-pressed') === 'true';
  }, id);
}

await clickHandle('gizmo-axis-x');
let cam = await getCamera();
check('click +X sets yaw to the right', angClose(cam.yaw, Math.PI / 2) && angClose(cam.pitch, 0));
check('click +X keeps distance and target', cam.distance === before.distance && cam.target[0] === before.target[0] && cam.target[2] === before.target[2]);
check('+X is pressed', (await page.getByTestId('gizmo-axis-x').getAttribute('aria-pressed')) === 'true');
check('opposite X is hidden on the right view', await page.getByTestId('gizmo-axis-x-neg').isHidden());

await setCamera({ yaw: 0.2, pitch: 0.15, distance: before.distance, target: before.target });
await page.waitForTimeout(50);
await clickHandle('gizmo-axis-x-neg');
cam = await getCamera();
check('click -X sets yaw to the left', angClose(cam.yaw, -Math.PI / 2) && angClose(cam.pitch, 0));
check('-X is pressed', (await page.getByTestId('gizmo-axis-x-neg').getAttribute('aria-pressed')) === 'true');

await setCamera({ yaw: 0.7, pitch: 0.55, distance: before.distance, target: before.target });
await page.getByTestId('fit-view').click();
await page.waitForTimeout(80);
await shot('gizmo-3d-default.png');

await clickHandle('gizmo-axis-z');
cam = await getCamera();
check('click Z sets the top pitch', angClose(cam.pitch, PITCH_LIMIT, 1e-6) && angClose(cam.yaw, 0));
check('Z is pressed', (await page.getByTestId('gizmo-axis-z').getAttribute('aria-pressed')) === 'true');
await shot('gizmo-top-z.png');

await setCamera({ yaw: 1.15, pitch: 0.2, distance: before.distance, target: before.target });
await page.waitForTimeout(50);
await clickHandle('gizmo-axis-y');
cam = await getCamera();
check('click Y sets the back view', angClose(Math.abs(cam.yaw), Math.PI) && angClose(cam.pitch, 0));
check('Y is pressed', (await page.getByTestId('gizmo-axis-y').getAttribute('aria-pressed')) === 'true');
await page.getByTestId('fit-view').click();
await page.waitForTimeout(60);
await shot('gizmo-y.png');

await setCamera({ yaw: 0.2, pitch: 0.1, distance: before.distance, target: before.target });
await page.waitForTimeout(50);
await clickHandle('gizmo-corner-p-p-p');
cam = await getCamera();
check(
  'corner sets the expected yaw/pitch',
  angClose(cam.yaw, Math.PI / 4) && angClose(cam.pitch, Math.asin(1 / Math.sqrt(3))),
);
check('corner is pressed', (await page.getByTestId('gizmo-corner-p-p-p').getAttribute('aria-pressed')) === 'true');
await page.getByTestId('fit-view').click();
await page.waitForTimeout(60);
await shot('gizmo-corner.png');

check('projection starts orthographic', (await projection()) === 'orthographic');
check('projection icon rests on ortho', (await page.locator('.projection-icon').getAttribute('class'))?.includes('at-rest') === true);
const orthoTitle = await page.locator('.camera-projection').getAttribute('title');
check('ortho title asks for perspective', orthoTitle === 'Включить перспективную проекцию');
await page.locator('.camera-projection').screenshot({ path: path.join(OUT, 'gizmo-proj-ortho-ru.png') });

const morphing = page.waitForFunction(() => {
  const icon = document.querySelector('.projection-icon');
  return !!icon && !icon.classList.contains('at-rest');
});
await page.getByTestId('view-persp').evaluate((el) => el.click());
await morphing;
check('projection toggled to perspective', (await projection()) === 'perspective');
check('icon morphs', ((await page.locator('.projection-icon').getAttribute('class')) ?? '').includes('at-rest') === false);
check('aria-pressed clears', (await page.locator('.camera-projection').getAttribute('aria-pressed')) === 'false');
check('view-axon still one', (await page.getByTestId('view-axon').count()) === 1);
await page.waitForTimeout(450);
check('icon rests after the morph', ((await page.locator('.projection-icon').getAttribute('class')) ?? '').includes('at-rest'));
const perspTitle = await page.locator('.camera-projection').getAttribute('title');
check('perspective title asks for ortho', perspTitle === 'Включить ортографическую проекцию');
await page.locator('.camera-projection').screenshot({ path: path.join(OUT, 'gizmo-proj-persp-ru.png') });

await page.getByTestId('view-axon').click();
await page.waitForTimeout(80);
check('view-axon returns to orthographic', (await projection()) === 'orthographic');

async function axisRgb() {
  return page.locator('.camera-axis.axis-x').first().evaluate((el) => getComputedStyle(el).color);
}

const lightX = await axisRgb();
const lightY = await page.locator('.camera-axis.axis-y').first().evaluate((el) => getComputedStyle(el).color);
const lightZ = await page.locator('.camera-axis.axis-z').first().evaluate((el) => getComputedStyle(el).color);
check('light +X is #c8372d', lightX === 'rgb(200, 55, 45)');
check('light +Y is #12807a', lightY === 'rgb(18, 128, 122)');
check('light +Z is #2f6fd0', lightZ === 'rgb(47, 111, 208)');

await page.getByTestId('settings-menu-summary').click();
await page.getByTestId('settings-theme').selectOption('dark');
await page.getByTestId('settings-dialog-close').click();
await page.waitForTimeout(150);
const darkX = await axisRgb();
const darkY = await page.locator('.camera-axis.axis-y').first().evaluate((el) => getComputedStyle(el).color);
const darkZ = await page.locator('.camera-axis.axis-z').first().evaluate((el) => getComputedStyle(el).color);
check('dark +X is #ff6b5e', darkX === 'rgb(255, 107, 94)');
check('dark +Y is #3cc4b4', darkY === 'rgb(60, 196, 180)');
check('dark +Z is #6db3ff', darkZ === 'rgb(109, 179, 255)');
await setCamera({ yaw: 0.7, pitch: 0.45, distance: before.distance, target: before.target });
await page.getByTestId('fit-view').click();
await page.waitForTimeout(80);
await shot('gizmo-dark.png');

await page.getByTestId('view-plan').click();
await page.waitForTimeout(200);
check('plan hides the gizmo again', (await page.getByTestId('camera-gizmo').count()) === 0);

await browser.close();

if (failures.length > 0) {
  console.error('\nFailed:', failures.join(', '));
  process.exit(1);
}
console.log('\nall camera-gizmo checks passed');
