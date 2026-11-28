/** What the in-app confirm dialog does with a keydown. */
export type ConfirmKeyDisposition = 'cancel' | 'tab' | 'pass' | 'swallow';

/**
 * Escape cancels. Tab stays in the dialog. Enter and Space activate the
 * focused button. Every other key is swallowed so it cannot reach app
 * shortcuts or the browser (Delete, Ctrl+N, Ctrl+O).
 */
export function confirmKeyDisposition(
  key: string,
  code: string,
  targetInDialog: boolean,
): ConfirmKeyDisposition {
  if (key === 'Escape' || code === 'Escape') return 'cancel';
  if (key === 'Tab' || code === 'Tab') return 'tab';
  if (
    targetInDialog &&
    (key === 'Enter' || code === 'Enter' || key === ' ' || code === 'Space')
  ) {
    return 'pass';
  }
  return 'swallow';
}

/**
 * App hotkeys listen on window in the capture phase and are registered
 * before this dialog exists, so the dialog cannot stop them. Callers bail
 * while the element is mounted.
 */
export function confirmDialogIsOpen(): boolean {
  return (
    typeof document !== 'undefined' &&
    document.querySelector('[data-testid="confirm-dialog"]') != null
  );
}
