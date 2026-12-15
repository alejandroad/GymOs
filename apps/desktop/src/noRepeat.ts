/**
 * Holding Enter presses a focused button again and again. For a button that
 * logs a set or finishes a session, and that focus moves to, one press must
 * be one action.
 */
import type { KeyboardEvent } from "react";

export function noRepeat(event: KeyboardEvent): void {
  if (event.repeat) {
    event.preventDefault();
  }
}
