import type { SceneDto } from "../types";

/**
 * Shared confirm-and-replace path for the built-in samples.
 * The caller owns the document (clear the file, apply the scene, set status).
 */
export function requestSampleLoad(request: {
  hasModel: boolean;
  dirty: boolean;
  confirmMessage: string;
  askConfirm: (message: string, run: () => void) => void;
  build: () => SceneDto;
  commit: (scene: SceneDto) => void;
  onError: (message: string) => void;
}): void {
  const load = () => {
    try {
      request.commit(request.build());
    } catch (err) {
      request.onError(err instanceof Error ? err.message : String(err));
    }
  };
  if (request.hasModel || request.dirty) {
    request.askConfirm(request.confirmMessage, load);
    return;
  }
  load();
}
