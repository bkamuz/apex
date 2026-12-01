/**
 * Horizontal offset of an upward type flyout, in the tool panel's box.
 * Centers on the type button, then clamps so the menu stays inside the panel.
 */
export function flyoutOffsetPx(
  buttonLeft: number,
  buttonWidth: number,
  flyoutWidth: number,
  panelWidth: number,
  margin = 0,
): number {
  const ideal = buttonLeft + buttonWidth / 2 - flyoutWidth / 2;
  const max = Math.max(margin, panelWidth - flyoutWidth - margin);
  return Math.min(Math.max(margin, ideal), max);
}
