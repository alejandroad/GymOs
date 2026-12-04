/**
 * Running a write from a component (DD-15, S-7).
 *
 * While a write is in flight the runner is busy, so its buttons disable
 * themselves. If it fails, the attempt is kept: `retry` resends the same
 * action, with the same command ID, and runs the same success handler. A
 * write that did reach the database before its reply was lost is then
 * replayed by the engine, which returns the first outcome and writes
 * nothing twice.
 *
 * Submitting the same thing again after a failure is a retry too, whichever
 * button was pressed: `key` says what is being sent, and a failed write with
 * the same key is resent instead of starting a new one.
 */
import { useCallback, useState } from "react";

import type { IpcError } from "./bindings";
import type { Action } from "./ipc";

/** A failed write, ready to be retried. */
export interface Failure {
  readonly error: IpcError;
  /** What was being sent. */
  readonly key: string;
  readonly attempt: () => Promise<void>;
}

export interface ActionRunner {
  readonly busy: boolean;
  readonly failure: Failure | null;
  /**
   * Runs `action`; on success calls `onSuccess` with its value. If the last
   * write failed with the same `key`, that one is resent instead.
   */
  readonly perform: <T>(key: string, action: Action<T>, onSuccess: (value: T) => void) => Promise<void>;
  /** Resends the failed action with its original command ID. */
  readonly retry: () => void;
  /** Forgets the failure without retrying. */
  readonly dismiss: () => void;
}

export function useAction(): ActionRunner {
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);

  const perform = useCallback(async <T>(key: string, action: Action<T>, onSuccess: (value: T) => void) => {
    if (failure?.key === key) {
      await failure.attempt();
      return;
    }
    const attempt = async (): Promise<void> => {
      setBusy(true);
      const outcome = await action.run();
      setBusy(false);
      if (outcome.ok) {
        setFailure(null);
        onSuccess(outcome.value);
      } else {
        setFailure({ error: outcome.error, key, attempt });
      }
    };
    await attempt();
  }, [failure]);

  const retry = useCallback(() => {
    if (failure !== null) {
      void failure.attempt();
    }
  }, [failure]);

  const dismiss = useCallback(() => {
    setFailure(null);
  }, []);

  return { busy, failure, perform, retry, dismiss };
}
