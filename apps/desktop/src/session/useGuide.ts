/**
 * Reading one entry's guide: last time, what to beat and how each set
 * compares, from one snapshot (DD-17). Nothing is computed here, and a
 * failed read never blocks logging.
 */
import { useCallback, useEffect, useState } from "react";

import type { EntryGuideDto, SessionDto } from "../bindings";
import { reads } from "../ipc";

export type GuideState =
  | { readonly kind: "loading" }
  | { readonly kind: "failed" }
  | {
      readonly kind: "ready";
      readonly guide: EntryGuideDto;
      /**
       * Whether it was read for the session as it is shown now. For a moment
       * after a set is logged it isn't, and its next target is the one that
       * was just done.
       */
      readonly current: boolean;
    };

export interface Guide {
  readonly state: GuideState;
  /** Reads it again, after it couldn't be read. */
  readonly retry: () => void;
}

/**
 * The guide is read again whenever the session is, because any change to
 * it can move the baseline, the pairs or the next target (DD-15). Until the
 * new one arrives, the old one stays.
 */
export function useGuide(session: SessionDto, entry: string): Guide {
  const [read, setRead] = useState<{ readonly session: SessionDto; readonly guide: EntryGuideDto | null } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const retry = useCallback(() => {
    setAttempt((n) => n + 1);
  }, []);
  useEffect(() => {
    const stale = new AbortController();
    void reads.entryGuide(session.id, entry).then((result) => {
      if (!stale.signal.aborted) {
        setRead({ session, guide: result.ok ? result.value : null });
      }
    });
    return () => {
      stale.abort();
    };
  }, [session, entry, attempt]);
  if (read === null) {
    return { state: { kind: "loading" }, retry };
  }
  return {
    state:
      read.guide === null
        ? { kind: "failed" }
        : { kind: "ready", guide: read.guide, current: read.session === session },
    retry,
  };
}
