/**
 * A session's title, note and times as typed into a form, and their
 * conversion to the complete values Rust stores.
 */
import type { SessionChangesDto, SessionDto, TimestampDto } from "../bindings";
import { parseLocalTime, toLocalTime } from "../format";

/** The fields as typed. The times are `datetime-local` values. */
export interface SessionDraft {
  readonly title: string;
  readonly note: string;
  readonly started: string;
  /** Empty while the session is in progress. */
  readonly ended: string;
}

export function sessionDraft(session: SessionDto): SessionDraft {
  return {
    title: session.title ?? "",
    note: session.note ?? "",
    started: toLocalTime(session.startedAt),
    ended: session.endedAt === null ? "" : toLocalTime(session.endedAt),
  };
}

/**
 * The changes to send, or a sentence saying what to fix. A time the user
 * didn't touch is sent back exactly as stored: the form shows minutes, and
 * rounding to them would move the session.
 */
export function toChanges(draft: SessionDraft, original: SessionDto): SessionChangesDto | string {
  const before = sessionDraft(original);
  let { startedAt } = original;
  if (draft.started !== before.started) {
    const parsed = parseLocalTime(draft.started, original.startedAt);
    if (parsed === null) {
      return "Enter when the session started.";
    }
    startedAt = parsed;
  }
  /* `null` keeps the end as it is. */
  let endedAt: TimestampDto | null = null;
  if (draft.ended !== before.ended) {
    endedAt = parseLocalTime(draft.ended, original.endedAt);
    if (endedAt === null) {
      return "Enter when the session ended.";
    }
  }
  return {
    title: draft.title.trim() === "" ? null : draft.title,
    note: draft.note.trim() === "" ? null : draft.note,
    startedAt,
    endedAt,
  };
}
