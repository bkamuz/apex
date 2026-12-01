/**
 * Projection button icon (Luch «Proj-Switch C5 Final»): a box in perspective
 * and in orthographic view, hidden edges dimmed. `animate` morphs with SMIL
 * for the same 0.4 s ease as the camera dolly. At rest, and with
 * prefers-reduced-motion, CSS shows the end state.
 */
import { PROJECTION_DURATION_MS, PROJECTION_EASE_SPLINE } from '../viewport/projectionMotion';

export { PROJECTION_DURATION_MS };

interface Box {
  front: string;
  hidden: string;
}

const ORTHO: Box = {
  front:
    'M3.5 44.5L3.5 16.55L16.55 3.5L44.5 3.5L44.5 31.45L31.45 44.5ZM3.5 16.55L31.45 16.55L31.45 44.5M31.45 16.55L44.5 3.5',
  hidden: 'M3.5 44.5L16.55 31.45L44.5 31.45M16.55 31.45L16.55 3.5',
};

const PERSPECTIVE: Box = {
  front:
    'M5.68 37.27L3.97 9.68L19.98 3.55L44.03 6.64L42.58 32.35L30.85 44.5ZM3.97 9.68L31.45 14.22L30.85 44.5M31.45 14.22L44.03 6.64',
  hidden: 'M5.68 37.27L20.32 27.28L42.58 32.35M20.32 27.28L19.98 3.55',
};

const STROKE = `fill="none" stroke="currentColor" stroke-width="3" stroke-linejoin="round" stroke-linecap="round" stroke-miterlimit="4"`;

const anim = (from: string, to: string): string =>
  `<animate attributeName="d" dur="${PROJECTION_DURATION_MS / 1000}s" fill="freeze" calcMode="spline" keyTimes="0;1" keySplines="${PROJECTION_EASE_SPLINE}" values="${from};${to}" begin="0s"/>`;

function edges(from: Box, to: Box, motion: boolean): string {
  const shown = motion ? from : to;
  return (
    `<path d="${shown.front}" ${STROKE}>${motion ? anim(from.front, to.front) : ''}</path>` +
    `<path d="${shown.hidden}" ${STROKE} opacity="0.45">${motion ? anim(from.hidden, to.hidden) : ''}</path>`
  );
}

function icon(from: Box, to: Box, animate: boolean): string {
  return (
    `<svg class="projection-icon${animate ? '' : ' at-rest'}" viewBox="0 0 48 48" aria-hidden="true">` +
    `<g class="pj-live">${edges(from, to, true)}</g><g class="pj-rest">${edges(from, to, false)}</g></svg>`
  );
}

/** Icon of the projection that is on now. `animate` plays the switch from the other one. */
export function projectionIcon(orthographic: boolean, animate: boolean): string {
  return orthographic ? icon(PERSPECTIVE, ORTHO, animate) : icon(ORTHO, PERSPECTIVE, animate);
}
