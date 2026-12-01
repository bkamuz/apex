import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useMediaQuery } from '../hooks/useMediaQuery';
import { useI18n } from '../i18n';
import {
  GIZMO_CENTER,
  GIZMO_HANDLES,
  SNAP_DURATION_MS,
  placeCameraGizmo,
  poseHandle,
  snapYawPitch,
  stepSnapPose,
  type GizmoHandle,
} from '../viewport/cameraGizmo';
import type { ProjectionMode, ViewportRenderer } from '../viewport/ViewportRenderer';
import type { YawPitch } from '../viewport/viewCube';
import { PROJECTION_DURATION_MS, projectionIcon } from './projectionIcon';

export interface CameraGizmoProps {
  renderer: ViewportRenderer | null;
  /** Hidden in plan navigation and until the renderer exists. */
  visible: boolean;
  projection: ProjectionMode;
  onSetProjection: (mode: ProjectionMode) => void;
}

function otherProjection(mode: ProjectionMode): ProjectionMode {
  switch (mode) {
    case 'orthographic':
      return 'perspective';
    case 'perspective':
      return 'orthographic';
    default: {
      const exhaustive: never = mode;
      return exhaustive;
    }
  }
}

function handleClass(handle: GizmoHandle): string {
  if (handle.kind === 'corner' || !handle.axis) return 'camera-axis camera-corner';
  const opposite = handle.kind === 'opposite' ? ' axis-opposite' : '';
  return `camera-axis axis-${handle.axis}${opposite}`;
}

function handleLabel(handle: GizmoHandle, translate: (key: string, params?: Record<string, string | number>) => string): string {
  if (handle.corner) {
    const { x, y, z } = handle.corner;
    return translate('camera.corner', {
      vertical: translate(y > 0 ? 'camera.corner.top' : 'camera.corner.bottom'),
      side: translate(x > 0 ? 'camera.corner.right' : 'camera.corner.left'),
      depth: translate(z > 0 ? 'camera.corner.front' : 'camera.corner.back'),
    });
  }
  return translate(handle.labelKey);
}

interface SnapAnim {
  from: YawPitch;
  to: YawPitch;
  startedAt: number;
}

/**
 * Luch camera gizmo: six axis handles, eight corners, and the projection
 * switch. Drag-orbit stays on the canvas. Snap keeps the orbit target and
 * distance and turns yaw/pitch toward the picked world direction.
 */
export function CameraGizmo({ renderer, visible, projection, onSetProjection }: CameraGizmoProps) {
  const { t } = useI18n();
  const reducedMotion = useMediaQuery('(prefers-reduced-motion: reduce)');
  const rootRef = useRef<HTMLDivElement>(null);
  const buttonRefs = useRef(new Map<string, HTMLButtonElement>());
  const lineRefs = useRef(new Map<string, SVGLineElement>());
  const snapRef = useRef<((direction: readonly [number, number, number]) => void) | null>(null);
  const applyRef = useRef<((yaw: number, pitch: number) => void) | null>(null);
  const reducedRef = useRef(reducedMotion);
  reducedRef.current = reducedMotion;
  const [morph, setMorph] = useState(false);

  useLayoutEffect(() => {
    if (!renderer || !visible) return;
    const cam = renderer.getCamera();
    applyRef.current?.(cam.yaw, cam.pitch);
  });

  useEffect(() => {
    if (!morph) return;
    const id = window.setTimeout(() => setMorph(false), PROJECTION_DURATION_MS);
    return () => window.clearTimeout(id);
  }, [morph, projection]);

  useLayoutEffect(() => {
    if (!visible || !renderer) return;
    let frame = 0;
    let lastYaw = Number.NaN;
    let lastPitch = Number.NaN;
    let anim: SnapAnim | null = null;

    const apply = (yaw: number, pitch: number) => {
      for (const handle of GIZMO_HANDLES) {
        const button = buttonRefs.current.get(handle.id);
        if (!button) continue;
        const pose = poseHandle(handle.direction, yaw, pitch, handle.kind);
        button.hidden = pose.hidden;
        const line = lineRefs.current.get(handle.id);
        if (pose.hidden) {
          line?.toggleAttribute('hidden', true);
          button.setAttribute('aria-pressed', 'false');
          continue;
        }
        button.style.left = `${pose.x}px`;
        button.style.top = `${pose.y}px`;
        button.style.zIndex = String(pose.zIndex);
        button.setAttribute('aria-pressed', pose.pressed ? 'true' : 'false');
        if (handle.kind === 'corner') button.classList.toggle('camera-corner-far', pose.far);
        if (line && pose.line) {
          line.toggleAttribute('hidden', false);
          line.setAttribute('x2', String(pose.line.x2));
          line.setAttribute('y2', String(pose.line.y2));
        }
      }
    };

    const tick = (now: number) => {
      if (anim) {
        const progress = Math.min(1, (now - anim.startedAt) / SNAP_DURATION_MS);
        const pose: YawPitch = stepSnapPose(anim.from, anim.to, progress);
        renderer.setCamera(pose);
        if (progress >= 1) anim = null;
      }
      const cam = renderer.getCamera();
      if (cam.yaw !== lastYaw || cam.pitch !== lastPitch) {
        lastYaw = cam.yaw;
        lastPitch = cam.pitch;
        apply(cam.yaw, cam.pitch);
      }
      frame = requestAnimationFrame(tick);
    };

    applyRef.current = apply;
    const initial = renderer.getCamera();
    lastYaw = initial.yaw;
    lastPitch = initial.pitch;
    apply(initial.yaw, initial.pitch);

    snapRef.current = (direction) => {
      const to = snapYawPitch(direction);
      if (reducedRef.current) {
        anim = null;
        renderer.setCamera(to);
        return;
      }
      const fromCam = renderer.getCamera();
      anim = {
        from: { yaw: fromCam.yaw, pitch: fromCam.pitch },
        to,
        startedAt: performance.now(),
      };
    };

    frame = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(frame);
      snapRef.current = null;
      applyRef.current = null;
    };
  }, [renderer, visible]);

  useLayoutEffect(() => {
    const gizmo = rootRef.current;
    if (!gizmo || !visible) return;
    const place = () => {
      const host = gizmo.offsetParent instanceof HTMLElement ? gizmo.offsetParent : null;
      if (!host) return;
      const hostRect = host.getBoundingClientRect();
      // The panel wrapper spans the canvas so a flyout can clamp. The visible
      // bar is the rail; a centered rail leaves the corner free.
      const railEl = document.querySelector<HTMLElement>('.tool-panel-rail');
      const rail = railEl && railEl.getClientRects().length > 0 ? railEl.getBoundingClientRect() : null;
      const fabEl = document.querySelector<HTMLElement>('.mobile-menu-fab');
      const fab = fabEl && fabEl.getClientRects().length > 0 ? fabEl.getBoundingClientRect() : null;
      const statusEl = document.querySelector<HTMLElement>('[data-testid="statusbar"]');
      const status = statusEl && statusEl.getClientRects().length > 0 ? statusEl.getBoundingClientRect() : null;
      const placed = placeCameraGizmo(
        hostRect,
        { width: gizmo.offsetWidth || 96, height: gizmo.offsetHeight || 128 },
        rail,
        fab,
        12,
        status,
      );
      gizmo.style.right = `${Math.round(placed.right)}px`;
      gizmo.style.bottom = `${Math.round(placed.bottom)}px`;
    };
    place();
    const observer = new ResizeObserver(place);
    observer.observe(gizmo);
    if (gizmo.offsetParent instanceof HTMLElement) observer.observe(gizmo.offsetParent);
    const railWatch = document.querySelector('.tool-panel-rail');
    if (railWatch) observer.observe(railWatch);
    const wrap = gizmo.closest('.viewport-wrap');
    if (wrap) observer.observe(wrap);
    const status = document.querySelector('[data-testid="statusbar"]');
    if (status) observer.observe(status);
    // Position-only changes (the panel moving to the bottom) do not resize.
    const mutations = new MutationObserver(place);
    if (railWatch) mutations.observe(railWatch, { attributes: true, attributeFilter: ['class', 'style'] });
    window.addEventListener('resize', place);
    return () => {
      observer.disconnect();
      mutations.disconnect();
      window.removeEventListener('resize', place);
    };
  }, [visible]);

  if (!visible || !renderer) return null;

  const ortho = projection === 'orthographic';
  const switchTitle = ortho ? t('camera.switchToPerspective') : t('camera.switchToOrtho');

  return (
    <div
      ref={rootRef}
      className="camera-gizmo"
      role="group"
      aria-label={t('camera.aria')}
      data-testid="camera-gizmo"
    >
      <div className="camera-axes">
        <svg viewBox="0 0 96 96" aria-hidden="true">
          {GIZMO_HANDLES.filter((handle) => handle.kind === 'positive').map((handle) => (
            <line
              key={handle.id}
              ref={(el) => {
                if (el) lineRefs.current.set(handle.id, el);
                else lineRefs.current.delete(handle.id);
              }}
              className={handle.axis ? `axis-${handle.axis}` : undefined}
              x1={GIZMO_CENTER}
              y1={GIZMO_CENTER}
              x2={GIZMO_CENTER}
              y2={GIZMO_CENTER}
            />
          ))}
        </svg>
        {GIZMO_HANDLES.map((handle) => {
          const label = handleLabel(handle, t);
          return (
            <button
              key={handle.id}
              ref={(el) => {
                if (el) buttonRefs.current.set(handle.id, el);
                else buttonRefs.current.delete(handle.id);
              }}
              type="button"
              className={handleClass(handle)}
              data-testid={handle.id}
              title={label}
              aria-label={label}
              onClick={(event) => {
                event.preventDefault();
                event.stopPropagation();
                snapRef.current?.(handle.direction);
              }}
            >
              {handle.letter}
            </button>
          );
        })}
      </div>
      <button
        type="button"
        className="camera-projection"
        data-testid={ortho ? 'view-axon' : 'view-persp'}
        aria-pressed={ortho}
        aria-label={t('camera.ortho')}
        title={switchTitle}
        onClick={(event) => {
          event.preventDefault();
          event.stopPropagation();
          setMorph(!reducedMotion);
          onSetProjection(otherProjection(projection));
        }}
      >
        <span
          className="camera-projection-glyph"
          data-testid={ortho ? 'view-persp' : 'view-axon'}
          aria-hidden="true"
          dangerouslySetInnerHTML={{ __html: projectionIcon(ortho, morph && !reducedMotion) }}
        />
      </button>
    </div>
  );
}
