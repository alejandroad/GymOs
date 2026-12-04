/**
 * Keeps keyboard focus somewhere sensible: when `open` turns false, focus
 * goes back to the element holding the returned ref, usually the button
 * that opened it.
 */
import { type RefObject, useEffect, useRef } from "react";

export function useReturnFocus<T extends HTMLElement>(open: boolean): RefObject<T | null> {
  const target = useRef<T>(null);
  const wasOpen = useRef(open);
  useEffect(() => {
    if (wasOpen.current && !open) {
      target.current?.focus();
    }
    wasOpen.current = open;
  }, [open]);
  return target;
}
