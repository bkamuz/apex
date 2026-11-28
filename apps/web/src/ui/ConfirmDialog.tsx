import { useEffect } from 'react';
import { useI18n } from '../i18n';

interface Props {
  message: string;
  onConfirm: () => void;
  onCancel: () => void;
}

/** In-app confirm. The browser dialog's Cancel button stays in the browser language. */
export function ConfirmDialog({ message, onConfirm, onCancel }: Props) {
  const { t } = useI18n();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onCancel();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onCancel]);

  return (
    <div className="modal-backdrop" role="presentation" data-testid="confirm-dialog-backdrop">
      <div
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
