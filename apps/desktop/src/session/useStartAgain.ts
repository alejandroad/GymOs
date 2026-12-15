/**
 * "Start again": a new session with the exercises and title of a past one
 * (W-2). Its sets are not copied, because nobody did them yet.
 */
import { action, writes } from "../ipc";
import { type ActionRunner, useAction } from "../useAction";

export interface StartAgain {
  readonly runner: ActionRunner;
  readonly start: (session: string) => void;
}

/** `onStarted` receives the new session. */
export function useStartAgain(onStarted: (session: string) => void): StartAgain {
  const runner = useAction();
  return {
    runner,
    start: (repeat) => {
      void runner.perform(
        `repeat ${repeat}`,
        action((commandId) => writes.startSession(commandId, { title: null, startedAt: null, repeat })),
        onStarted,
      );
    },
  };
}
