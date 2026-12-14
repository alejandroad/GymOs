/**
 * Your data in one file (DD-16): save a copy of everything, or add what a
 * copy holds. Rust opens the dialogs and handles the files; this screen
 * never sees a path, and it names a previewed file by its number.
 *
 * Importing always goes through a preview in words. If what is stored
 * changes before the user confirms, Rust refuses the import and the
 * preview goes away.
 */
import { useEffect, useRef, useState } from "react";

import type { ExportedDto, ImportCountsDto, ImportItemDto, ImportPreviewDto } from "../bindings";
import { ErrorNotice } from "../ErrorNotice";
import { formatWhen } from "../format";
import { action, files, writes } from "../ipc";
import { type ActionRunner, useAction } from "../useAction";

/** "1 session", "2 sessions". */
function counted(n: number, one: string, many: string): string {
  return `${String(n)} ${n === 1 ? one : many}`;
}

/** "3 exercises, 118 sessions and 12 runs or other activities". */
function contents(exercises: number, sessions: number, activities: number): string {
  return `${counted(exercises, "exercise", "exercises")}, ${counted(sessions, "session", "sessions")} and ${counted(
    activities,
    "run or other activity",
    "runs or other activities",
  )}`;
}

/** "118 new, 2 already here, 1 you deleted here will be skipped". */
function outcome({ new: added, identical, deleted }: ImportCountsDto): string {
  const parts = [
    added > 0 && `${String(added)} new`,
    identical > 0 && `${String(identical)} already here`,
    deleted > 0 && `${String(deleted)} you deleted here will be skipped`,
  ].filter((part) => part !== false);
  return parts.length === 0 ? "none" : parts.join(", ");
}

/** "The session from Tue, Dec 1, 2026, 07:30 AM (Push day)". */
function itemName(item: ImportItemDto): string {
  if (item.kind === "exercise") {
    return `The exercise “${item.name}”`;
  }
  const title = item.title === null ? "" : ` (${item.title})`;
  return `The ${item.kind} from ${formatWhen(item.startedAt)}${title}`;
}

interface PreviewProps {
  readonly preview: ImportPreviewDto;
  /** How many items would be added. */
  readonly added: number;
}

function Preview({ preview, added }: PreviewProps) {
  if (preview.conflict !== null) {
    return (
      <p>
        {itemName(preview.conflict)} isn’t the same in this file as in GymOs. Nothing can be imported from this file,
        because that would overwrite what you have.
      </p>
    );
  }
  return (
    <>
      <dl className="counts">
        <dt>Exercises</dt>
        <dd>{outcome(preview.exercises)}</dd>
        <dt>Sessions</dt>
        <dd>{outcome(preview.sessions)}</dd>
        <dt>Runs and other activities</dt>
        <dd>{outcome(preview.activities)}</dd>
      </dl>
      {added === 0 && <p>There is nothing new to import.</p>}
    </>
  );
}

interface SaveCopyProps {
  readonly exporting: ActionRunner;
  readonly busy: boolean;
}

function SaveCopy({ exporting, busy }: SaveCopyProps) {
  /* The last export's result: a file, or `null` if the dialog was cancelled. */
  const [last, setLast] = useState<{ exported: ExportedDto | null } | null>(null);

  /* The button is disabled while it works, which drops keyboard focus. */
  const button = useRef<HTMLButtonElement>(null);
  const saved = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (last !== null) {
      (last.exported === null ? button : saved).current?.focus();
    }
  }, [last]);

  function save() {
    exporting.dismiss();
    setLast(null);
    void exporting.perform("export", action(files.exportArchive), (exported) => {
      setLast({ exported });
    });
  }

  const failure = exporting.failure;
  const exported = last?.exported ?? null;
  return (
    <section className="card stacked" aria-labelledby="export-heading">
      <h2 id="export-heading">Save a copy</h2>
      <p className="muted">
        One file with every exercise, session and run you logged. You can read it in any text editor, and GymOs can
        import it on another computer.
      </p>
      <div className="actions">
        <button ref={button} type="button" className="primary" disabled={busy} onClick={save}>
          Save a copy of everything
        </button>
      </div>
      {failure !== null && <ErrorNotice error={failure.error} busy={busy} onRetry={save} />}
      {failure?.error.code === "DATA_INCONSISTENT" && (
        <p>
          No copy was saved. One cause is a run with a mistyped year: look for it at the top or bottom of Runs, correct
          its date, then try again.
        </p>
      )}
      {exported !== null && (
        <p role="status" tabIndex={-1} ref={saved}>
          Saved {contents(exported.exercises, exported.sessions, exported.activities)} to{" "}
          <strong>{exported.file}</strong>.
        </p>
      )}
    </section>
  );
}

/** What the import last did, which is also where focus goes. */
type Step =
  | { kind: "idle" }
  | { kind: "closed" }
  | { kind: "previewed"; preview: ImportPreviewDto }
  | { kind: "imported"; preview: ImportPreviewDto };

interface ImportCopyProps {
  readonly opening: ActionRunner;
  readonly importing: ActionRunner;
  readonly busy: boolean;
  readonly onImported: () => void;
}

function ImportCopy({ opening, importing, busy, onImported }: ImportCopyProps) {
  const [step, setStep] = useState<Step>({ kind: "idle" });

  /* The button that was pressed is disabled while it works, or is gone. */
  const openButton = useRef<HTMLButtonElement>(null);
  const message = useRef<HTMLElement>(null);
  const showMessage = (element: HTMLElement | null) => {
    message.current = element;
  };
  useEffect(() => {
    switch (step.kind) {
      case "idle":
        break;
      case "closed":
        openButton.current?.focus();
        break;
      case "previewed":
      case "imported":
        message.current?.focus();
        break;
    }
  }, [step]);

  /* These say that the preview no longer holds, so sending it again can't
   * help. It goes away, and the file has to be opened again. */
  const refused = importing.failure?.error.code;
  const outdated = refused === "PREVIEW_OUTDATED" || refused === "ARCHIVE_CONFLICT";
  useEffect(() => {
    if (outdated) {
      openButton.current?.focus();
    }
  }, [outdated]);

  function openFile() {
    opening.dismiss();
    importing.dismiss();
    setStep({ kind: "idle" });
    void opening.perform("open", action(files.previewImport), (preview) => {
      setStep(preview === null ? { kind: "closed" } : { kind: "previewed", preview });
    });
  }

  function confirm(preview: ImportPreviewDto) {
    void importing.perform(
      `import ${String(preview.preview)}`,
      action((commandId) => writes.importArchive(commandId, preview.preview)),
      () => {
        setStep({ kind: "imported", preview });
        onImported();
      },
    );
  }

  function cancel() {
    if (importing.failure !== null) {
      /* A failed import may still have been applied. */
      importing.dismiss();
      onImported();
    }
    setStep({ kind: "closed" });
  }

  const previewed = step.kind === "previewed" && !outdated ? step.preview : null;
  const added =
    previewed === null ? 0 : previewed.exercises.new + previewed.sessions.new + previewed.activities.new;
  const importable = previewed !== null && previewed.conflict === null && added > 0;

  return (
    <section className="card stacked" aria-labelledby="import-heading">
      <h2 id="import-heading">Import a copy</h2>
      <p className="muted">
        Adds what a file has and GymOs doesn’t. You see what would change first, and nothing you have is overwritten.
      </p>
      {previewed === null && (
        <div className="actions">
          <button ref={openButton} type="button" disabled={busy} onClick={openFile}>
            Open a file…
          </button>
        </div>
      )}
      {opening.failure !== null && <ErrorNotice error={opening.failure.error} busy={busy} onRetry={openFile} />}
      {outdated && importing.failure !== null && <ErrorNotice error={importing.failure.error} />}
      {previewed !== null && (
        <div role="group" aria-labelledby="preview-heading" className="stacked">
          <h3 id="preview-heading" tabIndex={-1} ref={showMessage}>
            {previewed.file}, saved {formatWhen(previewed.exportedAt)}
          </h3>
          <Preview preview={previewed} added={added} />
          {importing.failure !== null && (
            <ErrorNotice
              error={importing.failure.error}
              busy={busy}
              onRetry={() => {
                confirm(previewed);
              }}
            />
          )}
          <div className="actions">
            {importable && importing.failure === null && (
              <button
                type="button"
                className="primary"
                disabled={busy}
                onClick={() => {
                  confirm(previewed);
                }}
              >
                Import
              </button>
            )}
            <button type="button" className="secondary" disabled={busy} onClick={cancel}>
              {importable ? "Cancel" : "Close"}
            </button>
          </div>
        </div>
      )}
      {step.kind === "imported" && (
        <p role="status" tabIndex={-1} ref={showMessage}>
          Imported {contents(step.preview.exercises.new, step.preview.sessions.new, step.preview.activities.new)} from{" "}
          <strong>{step.preview.file}</strong>.
        </p>
      )}
    </section>
  );
}

interface Props {
  /** The database file. */
  readonly database: string;
  /** Called when an import was applied, or may have been. */
  readonly onImported: () => void;
}

export function Data({ database, onImported }: Props) {
  const exporting = useAction();
  const opening = useAction();
  const importing = useAction();
  /* One at a time, so that two dialogs are never open at once. */
  const busy = exporting.busy || opening.busy || importing.busy;
  return (
    <main>
      <h1 tabIndex={-1}>Data</h1>
      <SaveCopy exporting={exporting} busy={busy} />
      <ImportCopy opening={opening} importing={importing} busy={busy} onImported={onImported} />
      <section className="card stacked" aria-labelledby="location-heading">
        <h2 id="location-heading">Where your data is</h2>
        <p className="muted">
          Everything is in one database file on this computer. Before an update changes it, GymOs saves a backup in the
          same folder, with a name that ends in .bak.
        </p>
        <code className="path">{database}</code>
      </section>
    </main>
  );
}
