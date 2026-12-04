/** An error the user can read, with "Try again" for a failed write. */
import { useEffect, useRef } from "react";

import type { IpcError } from "./bindings";
import { errorMessage } from "./errors";

interface Props {
  readonly error: IpcError;
  /**
   * What "Try again" does. `"submit"` submits the surrounding form, so it
   * sends what the form says now; values that didn't change are resent with
   * their original command ID (`useAction`).
   */
  readonly onRetry?: (() => void) | "submit" | undefined;
  readonly onDismiss?: (() => void) | undefined;
  readonly busy?: boolean;
}

export function ErrorNotice({ error, onRetry, onDismiss, busy = false }: Props) {
  /* The button that was pressed is disabled while a write runs, which drops
   * keyboard focus. Pick it up here unless the user has moved on. */
  const retry = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (document.activeElement === document.body) {
      retry.current?.focus();
    }
  }, [error]);
  return (
    <div role="alert" className="error">
      <p>{errorMessage(error)}</p>
      {onRetry !== undefined && (
        <button
          ref={retry}
          type={onRetry === "submit" ? "submit" : "button"}
          onClick={onRetry === "submit" ? undefined : onRetry}
          disabled={busy}
        >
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
