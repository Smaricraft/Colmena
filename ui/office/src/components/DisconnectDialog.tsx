import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import "./DisconnectDialog.css";

export type DisconnectTask = {
  id: string;
  title: string;
  branch: string;
  worktree: string;
};

export type DisconnectOptions = {
  removeWorktrees: boolean;
  deleteBranches: boolean;
};

export type DisconnectResult = {
  removed: { id: string; branchDeleted: boolean }[];
  failed: { id: string; reason: string }[];
  branchesKept: { id: string; branch: string; reason: string }[];
  forgotten: boolean;
  notForgottenReason?: string;
};

export type DisconnectDialogProps = {
  projectName: string;
  tasks: DisconnectTask[];
  onConfirm: (options: DisconnectOptions) => Promise<DisconnectResult>;
  onClose: () => void;
};

function removedText(count: number): string | undefined {
  if (count === 0) {
    return undefined;
  }
  if (count === 1) {
    return "Removed 1 worktree.";
  }
  return `Removed ${count} worktrees.`;
}

function deletedText(count: number): string | undefined {
  if (count === 0) {
    return undefined;
  }
  if (count === 1) {
    return "Deleted 1 branch.";
  }
  return `Deleted ${count} branches.`;
}

export function DisconnectDialog({
  projectName,
  tasks,
  onConfirm,
  onClose,
}: DisconnectDialogProps) {
  const headingId = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const [removeWorktrees, setRemoveWorktrees] = useState(false);
  const [deleteBranches, setDeleteBranches] = useState(false);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<DisconnectResult | undefined>();
  const [failed, setFailed] = useState(false);
  const confirmLock = useRef(false);

  useEffect(() => {
    headingRef.current?.focus();
  }, []);

  const hasTasks = tasks.length > 0;
  const confirmDisabled = running || (hasTasks && !removeWorktrees);

  function onDialogKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Escape") {
      return;
    }
    if (running) {
      event.preventDefault();
      return;
    }
    event.preventDefault();
    onClose();
  }

  async function confirm() {
    if (confirmDisabled || confirmLock.current) {
      return;
    }
    confirmLock.current = true;
    setRunning(true);
    setFailed(false);
    try {
      const next = await onConfirm({
        removeWorktrees,
        deleteBranches,
      });
      setResult(next);
    } catch {
      setFailed(true);
      confirmLock.current = false;
    } finally {
      setRunning(false);
    }
  }

  const titleById = new Map(tasks.map((task) => [task.id, task.title]));
  const removedLine = result ? removedText(result.removed.length) : undefined;
  const deletedCount = result
    ? result.removed.filter((item) => item.branchDeleted).length
    : 0;
  const deletedLine = result ? deletedText(deletedCount) : undefined;

  return (
    <div
      className="colmena-office-disconnect"
      data-testid="disconnect-dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby={headingId}
      onKeyDown={onDialogKeyDown}
    >
      <h2
        id={headingId}
        ref={headingRef}
        className="colmena-office-disconnect-heading"
        tabIndex={-1}
      >
        Disconnect {projectName}
      </h2>

      {result ? (
        <div data-testid="disconnect-result">
          {removedLine ? <p>{removedLine}</p> : null}
          {deletedLine ? <p>{deletedLine}</p> : null}
          {result.failed.length > 0 ? (
            <>
              <p>Kept, because they need your attention:</p>
              <ul>
                {result.failed.map((item) => (
                  <li key={item.id}>
                    {titleById.get(item.id) ?? item.id}: {item.reason}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
          {result.branchesKept.length > 0 ? (
            <>
              <p>Branches kept:</p>
              <ul>
                {result.branchesKept.map((item) => (
                  <li key={`${item.id}:${item.branch}`}>
                    {item.branch}: {item.reason}
                  </li>
                ))}
              </ul>
            </>
          ) : null}
          {result.forgotten ? (
            <p>Colmena has forgotten this project.</p>
          ) : (
            <p>
              {result.notForgottenReason ??
                "Colmena still remembers this project."}
            </p>
          )}
          <button
            type="button"
            data-testid="disconnect-close"
            onClick={onClose}
          >
            Close
          </button>
        </div>
      ) : (
        <>
          <p>
            Colmena will forget this project and its tasks. Your files and your
            git history are not touched.
          </p>
          {hasTasks ? (
            <>
              <label>
                <input
                  type="checkbox"
                  data-testid="disconnect-worktrees"
                  checked={removeWorktrees}
                  disabled={running}
                  onChange={(event) => {
                    const checked = event.target.checked;
                    setRemoveWorktrees(checked);
                    if (!checked) {
                      setDeleteBranches(false);
                    }
                  }}
                />
                Also remove the worktrees Colmena made ({tasks.length})
              </label>
              <ul className="colmena-office-disconnect-tasks">
                {tasks.map((task) => (
                  <li key={task.id}>
                    {task.title} {task.branch} {task.worktree}
                  </li>
                ))}
              </ul>
              <label>
                <input
                  type="checkbox"
                  data-testid="disconnect-branches"
                  checked={deleteBranches}
                  disabled={running || !removeWorktrees}
                  onChange={(event) => setDeleteBranches(event.target.checked)}
                />
                Also delete their branches when they are merged
              </label>
              <p>Branches that are not merged are always kept.</p>
              {!removeWorktrees ? (
                <p>
                  Colmena can only forget this project once its worktrees are
                  removed. Check the box above to remove them.
                </p>
              ) : null}
            </>
          ) : null}
          {running ? <p>Disconnecting…</p> : null}
          {failed ? <p role="alert">Disconnecting failed.</p> : null}
          <div className="colmena-office-disconnect-actions">
            <button
              type="button"
              data-testid="disconnect-confirm"
              disabled={confirmDisabled}
              onClick={() => {
                void confirm();
              }}
            >
              Disconnect
            </button>
            <button
              type="button"
              data-testid="disconnect-cancel"
              disabled={running}
              onClick={onClose}
            >
              Cancel
            </button>
          </div>
        </>
      )}
    </div>
  );
}
