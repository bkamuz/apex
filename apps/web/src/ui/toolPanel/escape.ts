/**
 * Escape closes the tool flyout before the editor cancels a gesture.
 * The panel registers the closer; App calls it from the window key handler.
 */
let closer: (() => boolean) | null = null;

export function registerToolPanelEscape(fn: () => boolean): () => void {
  closer = fn;
  return () => {
    if (closer === fn) closer = null;
  };
}

export function closeToolPanelFlyout(): boolean {
  return closer?.() ?? false;
}
