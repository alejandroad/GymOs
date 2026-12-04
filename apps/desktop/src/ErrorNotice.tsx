/** An error the user can read, with "Try again" for a failed write. */
import type { IpcError } from "./bindings";
import { errorMessage } from "./errors";

interface Props {
  readonly error: IpcError;
  /** Resends the failed action with its original command ID. */
  readonly onRetry?: (() => void) | undefined;
  readonly onDismiss?: (() => void) | undefined;
  readonly busy?: boolean;
}

export function ErrorNotice({ error, onRetry, onDismiss, busy = false }: Props) {
  return (
    <div role="alert" className="error">
      <p>{errorMessage(error)}</p>
      {onRetry !== undefined && (
        <button type="button" onClick={onRetry} disabled={busy}>
          Try again
        </button>
      )}
      {onDismiss !== undefined && (
        <button type="button" className="secondary" onClick={onDismiss} disabled={busy}>
          Dismiss
        </button>
      )}
    </div>
  );
}
