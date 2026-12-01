import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode, type Ref } from 'react';
import { tabDisplayLabel, toolDisplayLabel, toolDisplayTitle, useI18n } from '../../i18n';
import type { Tool, ToolGeometry, ToolIconName } from '../../tools/Tool';
import { ApexIcons } from '../../tools/icons';
import { shortcutForCommand } from '../shortcuts';
import { ToolIconGlyph } from '../ToolIcon';
import { buildToolPanel, showModifyPanel, type ToolPanelGroup, type ToolPanelSection } from './buildToolPanel';
import { registerToolPanelEscape } from './escape';
import { flyoutOffsetPx } from './flyoutPlace';
import { loadToolPanelCollapsed, loadToolPanelType, saveToolPanelCollapsed, saveToolPanelType } from './prefs';

export interface FloatingToolPanelProps {
  tools: readonly Tool[];
  activeToolId: string;
  onActivateTool: (id: string) => void;
  selectedCount: number;
  /** Selection-dependent commands appended to Modify (Attach top / base). */
  modifyExtra?: ReactNode;
}

function shortcutHint(tool: Tool): string | undefined {
  return shortcutForCommand(`tool:${tool.id}`) ?? tool.shortcut;
}

/** Type-rail glyphs. Flyout rows keep each tool's own icon. */
function typeIcon(id: ToolGeometry): ToolIconName {
  switch (id) {
    case 'select':
      return ApexIcons.typeSelect;
    case 'linear':
      return ApexIcons.typeLinear;
    case 'point':
      return ApexIcons.typePoint;
    case 'area':
      return ApexIcons.typeArea;
    case 'grids':
      return ApexIcons.typeGrids;
    case 'annotation':
      return ApexIcons.typeAnnotation;
    case 'modify':
      return ApexIcons.typeModify;
    default: {
      const _never: never = id;
      return _never;
    }
  }
}

function ToolRow({
  tool,
  active,
  onActivate,
  onClose,
}: {
  tool: Tool;
  active: boolean;
  onActivate: (id: string) => void;
  onClose: () => void;
}) {
  const label = toolDisplayLabel(tool);
  const key = shortcutHint(tool);
  const tip = toolDisplayTitle(tool);
  // Pointerdown starts the tool (an inspector blur can swallow the click).
  // The flyout stays mounted until click, so the click does not fall through
  // onto the canvas underneath.
  const fromPointer = useRef(false);
  return (
    <button
      type="button"
      className={active ? 'tool-flyout-item active' : 'tool-flyout-item'}
      aria-label={label}
      aria-pressed={active}
      title={key ? `${tip} (${key})` : tip}
      data-testid={`tool-${tool.id}`}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        fromPointer.current = true;
        onActivate(tool.id);
      }}
      onClick={() => {
        if (!fromPointer.current) onActivate(tool.id);
        fromPointer.current = false;
        onClose();
      }}
    >
      <ToolIconGlyph icon={tool.icon} size={16} />
      <span className="tool-flyout-label">{label}</span>
      {key ? (
        <kbd className="tool-flyout-key" aria-hidden="true">
          {key}
        </kbd>
      ) : null}
    </button>
  );
}

function Flyout({
  section,
  label,
  activeToolId,
  onActivate,
  onClose,
  extra,
  style,
  flyoutRef,
}: {
  section: ToolPanelSection;
  label: string;
  activeToolId: string;
  onActivate: (id: string) => void;
  onClose: () => void;
  extra?: ReactNode;
  style?: CSSProperties;
  flyoutRef?: Ref<HTMLDivElement>;
}) {
  const { t } = useI18n();
  const showHeads = section.groups.some((group) => group.id !== '') || section.groups.length > 1;
  return (
    <div
      ref={flyoutRef}
      className="tool-flyout"
      style={style}
      role="menu"
      aria-label={label}
      data-testid="tool-flyout"
      data-type={section.id}
    >
      {section.groups.map((group) => (
        <FlyoutGroup
          key={group.id || 'tools'}
          group={group}
          showHead={showHeads && group.id !== ''}
          activeToolId={activeToolId}
          onActivate={onActivate}
          onClose={onClose}
          sectionId={section.id}
        />
      ))}
      {extra ? (
        <div className="tool-flyout-extra" role="group" aria-label={t('toolPanel.type.modify')}>
          {extra}
        </div>
      ) : null}
    </div>
  );
}

function FlyoutGroup({
  group,
  showHead,
  activeToolId,
  onActivate,
  onClose,
  sectionId,
}: {
  group: ToolPanelGroup;
  showHead: boolean;
  activeToolId: string;
  onActivate: (id: string) => void;
  onClose: () => void;
  sectionId: string;
}) {
  const head = group.id ? tabDisplayLabel(group.id, group.label) : '';
  return (
    <div className="tool-flyout-group" role="group" aria-label={head || undefined} data-testid={`tool-group-${sectionId}-${group.id || 'tools'}`}>
      {showHead ? <div className="tool-flyout-discipline">{head}</div> : null}
      {group.tools.map((tool) => (
        <ToolRow
          key={tool.id}
          tool={tool}
          active={activeToolId === tool.id}
          onActivate={onActivate}
          onClose={onClose}
        />
      ))}
    </div>
  );
}

/**
 * Tool bar along the bottom of the viewport.
 * The first level is geometric type; a click opens that type's tools upward,
 * grouped by discipline. Modify appears only with a selection.
 */
export function FloatingToolPanel({
  tools,
  activeToolId,
  onActivateTool,
  selectedCount,
  modifyExtra,
}: FloatingToolPanelProps) {
  const { t } = useI18n();
  const model = useMemo(() => buildToolPanel(tools), [tools]);
  const modifyVisible = showModifyPanel(selectedCount, activeToolId, tools);
  const storage = typeof window === 'undefined' ? undefined : window.localStorage;

  const [collapsed, setCollapsed] = useState(() => loadToolPanelCollapsed(storage));
  const [openType, setOpenType] = useState<ToolGeometry | null>(null);
  const typeFromPointer = useRef(false);
  const [remembered, setRemembered] = useState<ToolGeometry | null>(() => loadToolPanelType(storage));
  const panelRef = useRef<HTMLDivElement>(null);
  const flyoutRef = useRef<HTMLDivElement>(null);
  const [flyoutLeft, setFlyoutLeft] = useState(0);

  const sections = useMemo(() => {
    const list = [...model.types];
    if (modifyVisible && model.modify) list.push(model.modify);
    return list;
  }, [model, modifyVisible]);

  const openSection = sections.find((section) => section.id === openType) ?? null;

  const open = useCallback(
    (id: ToolGeometry) => {
      setOpenType((current) => (current === id ? null : id));
      setRemembered(id);
      saveToolPanelType(storage, id);
    },
    [storage],
  );

  useEffect(() => {
    return registerToolPanelEscape(() => {
      if (!openType) return false;
      setOpenType(null);
      return true;
    });
  }, [openType]);

  useEffect(() => {
    if (!openType) return;
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      // The icon svg is rewritten on the render this event caused, so the
      // original target can be detached before the event reaches document.
      // composedPath still lists the panel it started in.
      const startedInPanel = event.composedPath().some(
        (node) => node instanceof Element && node.getAttribute('data-testid') === 'tool-panel',
      );
      if (startedInPanel) return;
      const panel = document.querySelector('[data-testid="tool-panel"]');
      if (panel && panel.contains(target)) return;
      setOpenType(null);
    };
    document.addEventListener('pointerdown', onPointerDown);
    return () => document.removeEventListener('pointerdown', onPointerDown);
  }, [openType]);

  useEffect(() => {
    if (openType && !sections.some((section) => section.id === openType)) setOpenType(null);
  }, [openType, sections]);

  useLayoutEffect(() => {
    if (!openType || collapsed) return;
    const placeFlyout = () => {
      const panel = panelRef.current;
      const flyout = flyoutRef.current;
      if (!panel || !flyout) return;
      const button = panel.querySelector<HTMLElement>(`[data-testid="tool-type-${openType}"]`);
      if (!button) return;
      const panelRect = panel.getBoundingClientRect();
      const buttonRect = button.getBoundingClientRect();
      setFlyoutLeft(
        flyoutOffsetPx(buttonRect.left - panelRect.left, buttonRect.width, flyout.offsetWidth, panelRect.width),
      );
    };
    placeFlyout();
    const observer = new ResizeObserver(placeFlyout);
    if (panelRef.current) observer.observe(panelRef.current);
    window.addEventListener('resize', placeFlyout);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', placeFlyout);
    };
  }, [openType, collapsed, sections]);

  const toggleCollapsed = () => {
    setCollapsed((value) => {
      const next = !value;
      saveToolPanelCollapsed(storage, next);
      return next;
    });
    setOpenType(null);
  };

  const typeLabel = (id: ToolGeometry) => t(`toolPanel.type.${id}`);

  return (
    <div
      ref={panelRef}
      className={`tool-panel${collapsed ? ' is-collapsed' : ''}`}
      data-testid="tool-panel"
      data-collapsed={collapsed ? 'true' : 'false'}
      data-remembered={remembered ?? ''}
    >
      {!collapsed && openSection ? (
        <Flyout
          section={openSection}
          label={typeLabel(openSection.id)}
          activeToolId={activeToolId}
          onActivate={onActivateTool}
          onClose={() => setOpenType(null)}
          extra={openSection.id === 'modify' ? modifyExtra : undefined}
          flyoutRef={flyoutRef}
          style={{ left: flyoutLeft }}
        />
      ) : null}
      <div className="tool-panel-rail" role="toolbar" aria-label={t('toolPanel.types')}>
        {collapsed ? (
          <button
            type="button"
            className="tool-panel-collapse"
            data-testid="tool-panel-expand"
            title={t('toolPanel.expand')}
            aria-label={t('toolPanel.expand')}
            onClick={toggleCollapsed}
          >
            ▴
          </button>
        ) : (
          <>
            {sections.map((section) => {
              const label = typeLabel(section.id);
              const containsActive = section.groups.some((group) =>
                group.tools.some((tool) => tool.id === activeToolId),
              );
              const expanded = openType === section.id;
              return (
                <button
                  key={section.id}
                  type="button"
                  className={[
                    'tool-type-btn',
                    expanded ? 'is-open' : '',
                    containsActive ? 'is-active' : '',
                    remembered === section.id ? 'is-remembered' : '',
                    section.id === 'modify' ? 'tool-type-btn--modify' : '',
                  ]
                    .filter(Boolean)
                    .join(' ')}
                  aria-label={label}
                  aria-expanded={expanded}
                  title={label}
                  data-testid={`tool-type-${section.id}`}
                  onPointerDown={(e) => {
                    if (e.button !== 0) return;
                    // Open on pointerdown. Blurring an inspector field can
                    // re-render before click and swallow that click.
                    typeFromPointer.current = true;
                    open(section.id);
                  }}
                  onClick={() => {
                    if (typeFromPointer.current) {
                      typeFromPointer.current = false;
                      return;
                    }
                    open(section.id);
                  }}
                >
                  <ToolIconGlyph icon={typeIcon(section.id)} size={24} />
                  <span className="tool-type-label">{label}</span>
                </button>
              );
            })}
            <button
              type="button"
              className="tool-panel-collapse"
              data-testid="tool-panel-collapse"
              title={t('toolPanel.collapse')}
              aria-label={t('toolPanel.collapse')}
              onClick={toggleCollapsed}
            >
              ▾
            </button>
          </>
        )}
      </div>
    </div>
  );
}
