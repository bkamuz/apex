import { useEffect, useRef } from 'react';
import { useI18n } from '../i18n';
import { confirmKeyDisposition } from './confirmKeys';

interface Props {
  message: string;
  onConfirm: () => void;
  onCancel: () => void;
}

const FOCUSABLE = 'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/** In-app confirm. The browser dialog's Cancel button stays in the browser language. */
export function ConfirmDialog({ message, onConfirm, onCancel }: Props) {
  const { t } = useI18n();
  const dialogRef = useRef<HTMLDivElement>(null);
  const onCancelRef = useRef(onCancel);
  onCancelRef.current = onCancel;

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    const previouslyFocused =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const focusables = () => [...dialog.querySelectorAll<HTMLElement>(FOCUSABLE)];
    requestAnimationFrame(() => focusables().at(-1)?.focus());

    const onKey = (event: KeyboardEvent) => {
      const targetInDialog = event.target instanceof Node && dialog.contains(event.target);
      const disposition = confirmKeyDisposition(event.key, event.code, targetInDialog);
      if (disposition === 'cancel') {
        event.preventDefault();
        event.stopImmediatePropagation();
        onCancelRef.current();
        return;
      }
      if (disposition === 'tab') {
        const nodes = focusables();
        const first = nodes[0];
        const last = nodes.at(-1);
        if (!first || !last) {
          event.preventDefault();
          event.stopImmediatePropagation();
          return;
        }
        const active = document.activeElement;
        const inside = active instanceof Node && dialog.contains(active);
        if (event.shiftKey && (!inside || active === first)) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && (!inside || active === last)) {
          event.preventDefault();
          first.focus();
        }
        event.stopImmediatePropagation();
        return;
      }
      if (disposition === 'pass') return;
      event.preventDefault();
      event.stopImmediatePropagation();
    };

    // Capture phase. App hotkeys listen on the same phase and may already
    // be registered, so they bail on confirmDialogIsOpen(). This listener
    // blocks the browser default and any listener registered later.
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      if (previouslyFocused?.isConnected) previouslyFocused.focus();
    };
  }, []);

  return (
    <div className="modal-backdrop" role="presentation" data-testid="confirm-dialog-backdrop">
      <div
        ref={dialogRef}
        className="confirm-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="confirm-dialog-message"
        data-testid="confirm-dialog"
        onMouseDown={(event) => event.stopPropagation()}
      >
        <p id="confirm-dialog-message">{message}</p>
        <div className="confirm-dialog-actions">
          <button type="button" data-testid="confirm-cancel" onClick={onCancel}>
            {t('chrome.confirmCancel')}
          </button>
          <button type="button" data-testid="confirm-accept" autoFocus onClick={onConfirm}>
            {t('chrome.confirmAccept')}
          </button>
        </div>
      </div>
    </div>
  );
}
