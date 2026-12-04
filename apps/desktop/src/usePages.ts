/**
 * A list read newest first, a page at a time (T-6): past sessions, runs.
 * Only the newest read counts, so a slow or repeated one never appends the
 * same page twice.
 */
import { useCallback, useEffect, useRef, useState } from "react";

import type { IpcError } from "./bindings";
import type { Outcome } from "./ipc";

/** Items per page. */
export const PAGE_SIZE = 20;

/** The most items one read may ask for; Rust refuses more. */
const MAX_READ = 200;

export interface Page<T, C> {
  readonly items: readonly T[];
  readonly next: C | null;
}

export interface Pages<T> {
  readonly items: readonly T[];
  /** Whether the first page has arrived. */
  readonly loaded: boolean;
  readonly loading: boolean;
  readonly error: IpcError | null;
  /** Whether there may be older items. */
  readonly hasMore: boolean;
  /** Reads the next page. */
  readonly more: () => void;
  /** Repeats the read that failed. */
  readonly retry: () => void;
  /** Reads what is shown again, after a change. */
  readonly reload: () => void;
}

/** `read` must be the same function on every render. */
export function usePages<T, C>(read: (cursor: C | null, limit: number) => Promise<Outcome<Page<T, C>>>): Pages<T> {
  const [items, setItems] = useState<readonly T[]>([]);
  const [next, setNext] = useState<C | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<IpcError | null>(null);
  const newest = useRef(0);
  const lastRead = useRef<{ cursor: C | null; limit: number }>({ cursor: null, limit: PAGE_SIZE });

  /* A null cursor replaces the list; any other appends to it. */
  const load = useCallback(
    (cursor: C | null, limit: number) => {
      newest.current += 1;
      const mine = newest.current;
      lastRead.current = { cursor, limit };
      void read(cursor, limit).then((page) => {
        if (mine !== newest.current) {
          return;
        }
        setLoading(false);
        if (!page.ok) {
          setError(page.error);
          return;
        }
        setError(null);
        setItems((shown) => (cursor === null ? page.value.items : [...shown, ...page.value.items]));
        setNext(page.value.next);
        setLoaded(true);
      });
    },
    [read],
  );

  useEffect(() => {
    load(null, PAGE_SIZE);
  }, [load]);

  return {
    items,
    loaded,
    loading,
    error,
    hasMore: next !== null,
    more: () => {
      setLoading(true);
      load(next, PAGE_SIZE);
    },
    retry: () => {
      setLoading(true);
      load(lastRead.current.cursor, lastRead.current.limit);
    },
    reload: () => {
      setLoading(true);
      load(null, Math.min(Math.max(items.length + 1, PAGE_SIZE), MAX_READ));
    },
  };
}
