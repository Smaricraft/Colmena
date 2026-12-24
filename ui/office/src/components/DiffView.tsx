import { parseUnifiedDiff } from "../model/diff.ts";
import "./DiffView.css";

export type DiffFileSummary = {
  path: string;
  added: number | null;
  removed: number | null;
  binary: boolean;
};

export type DiffViewProps = {
  files: readonly DiffFileSummary[];
  text: string;
  untracked: readonly string[];
  truncated: boolean;
  loading?: boolean;
  error?: string;
  onRefresh: () => void;
};

function formatCounts(file: DiffFileSummary): string {
  if (file.binary) {
    return "binary";
  }
  const add = file.added ?? 0;
  const rem = file.removed ?? 0;
  return `+${add} −${rem}`;
}

function DiffToolbar({ onRefresh }: { onRefresh: () => void }) {
  return (
    <div className="colmena-office-diff-toolbar">
      <button type="button" onClick={onRefresh}>
        Refresh
      </button>
    </div>
  );
}

export function DiffView({
  files,
  text,
  untracked,
  truncated,
  loading,
  error,
  onRefresh,
}: DiffViewProps) {
  const parsed = parseUnifiedDiff(text);
  const hasContent = files.length > 0 || untracked.length > 0;

  return (
    <div className="colmena-office-diff-view" data-testid="diff-view">
      <DiffToolbar onRefresh={onRefresh} />

      {loading ? (
        <p className="colmena-office-diff-status">Loading diff…</p>
      ) : null}

      {!loading && error ? (
        <p className="colmena-office-diff-error" role="alert">
          {error}
        </p>
      ) : null}

      {!loading && !error && !hasContent ? (
        <p className="colmena-office-diff-status">No changes yet.</p>
      ) : null}

      {!loading && !error && hasContent ? (
        <>
          {truncated ? (
            <p className="colmena-office-diff-truncated">
              This diff is too large and was cut.
            </p>
          ) : null}

          <ul className="colmena-office-diff-file-list">
            {files.map((file) => (
              <li key={file.path}>
                <span className="colmena-office-diff-file-path">{file.path}</span>
                <span className="colmena-office-diff-file-counts">
                  {formatCounts(file)}
                </span>
              </li>
            ))}
          </ul>

          {parsed.map((file, index) =>
            file.path ? (
              <section
                key={`${file.path}:${index}`}
                className="colmena-office-diff-file"
              >
                <h3 className="colmena-office-diff-file-title">{file.path}</h3>
                {file.hunks.map((hunk, hunkIndex) => (
                  <div key={hunkIndex} className="colmena-office-diff-hunk">
                    {hunk.header ? (
                      <pre className="colmena-office-diff-hunk-header">
                        {hunk.header}
                      </pre>
                    ) : null}
                    <pre className="colmena-office-diff-lines">
                      {hunk.lines.map((line, lineIndex) => (
                        <div
                          key={lineIndex}
                          className={`colmena-office-diff-line colmena-office-diff-line--${line.kind}`}
                        >
                          {line.text}
                        </div>
                      ))}
                    </pre>
                  </div>
                ))}
              </section>
            ) : null,
          )}

          {untracked.length > 0 ? (
            <section className="colmena-office-diff-untracked">
              <h3>New files</h3>
              <ul>
                {untracked.map((path) => (
                  <li key={path}>{path}</li>
                ))}
              </ul>
            </section>
          ) : null}
        </>
      ) : null}
    </div>
  );
}