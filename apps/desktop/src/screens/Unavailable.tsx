/**
 * The screen when the database couldn't be opened (T-8). Nothing was
 * changed, so the user can update GymOs or restore a backup and reopen it.
 */
import type { IpcError, SchemaVersionsDto } from "../bindings";
import { errorMessage } from "../errors";

interface Props {
  readonly error: IpcError;
  readonly database: string | null;
  readonly backups: string | null;
  readonly schema: SchemaVersionsDto | null;
}

export function Unavailable({ error, database, backups, schema }: Props) {
  return (
    <main className="unavailable">
      <h1>GymOs can't open your data</h1>
      <p role="alert">{errorMessage(error)}</p>
      {schema !== null && (
        <p>
          It uses schema {schema.found}; this build supports up to schema {schema.supported}. Install a newer
          GymOs to open it.
        </p>
      )}
      <p>Your database was left exactly as it was.</p>
      <dl>
        {database !== null && (
          <>
            <dt>Database</dt>
            <dd>
              <code>{database}</code>
            </dd>
          </>
        )}
        {backups !== null && (
          <>
            <dt>Backups are kept in</dt>
            <dd>
              <code>{backups}</code>
            </dd>
          </>
        )}
      </dl>
    </main>
  );
}
