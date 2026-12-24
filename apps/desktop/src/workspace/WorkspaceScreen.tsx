import "./workspace.css";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import {
  AgentRoster,
  TerminalView,
  stateGroup,
  type OfficeActivity,
  type OfficeAgentKind,
  type RosterAgent,
} from "@colmena/office";
import { decodeFrame } from "./frames";
import { FOLDER_KEY, PRESETS, type PresetId, type SessionInfo } from "./types";

const REFRESH_MS = 1000;
// eslint-disable-next-line no-control-regex
const CURSOR_REPORT = /^\x1b\[\d+;\d+R$/;

const KIND: Record<PresetId, OfficeAgentKind> = {
  claude: "claude_code",
  grok: "grok_build",
  opencode: "opencode",
  shell: "other",
};

function activityOf(s: SessionInfo): OfficeActivity {
  if (s.state === "running") {
    return "running";
  }
  return s.exit_code === 0 || s.stopped_by_user ? "idle" : "failed";
}

function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Something went wrong";
}

function readStoredFolder(): string {
  try {
    return window.localStorage.getItem(FOLDER_KEY) ?? "";
  } catch {
    return "";
  }
}

export type WorkspaceScreenProps = { onBack: () => void };

export function WorkspaceScreen({ onBack }: WorkspaceScreenProps) {
  const [folderInput, setFolderInput] = useState(readStoredFolder);
  const [opened, setOpened] = useState(false);
  const [sessions, setSessions] = useState<SessionInfo[]>([]);
  const [selectedId, setSelectedId] = useState<string | undefined>();
  const [menuOpen, setMenuOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [now, setNow] = useState(() => Date.now());

  const refresh = useCallback(async () => {
    try {
      const list = await invoke<SessionInfo[]>("workspace_list");
      setSessions(list);
      setNow(Date.now());
      setSelectedId((cur) =>
        cur && list.some((s) => s.id === cur) ? cur : undefined,
      );
    } catch (e) {
      setError(errorText(e));
    }
  }, []);

  useEffect(() => {
    // Initial load and the one-second refresh while the screen is open.
    void refresh();
    const timer = window.setInterval(() => void refresh(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const openFolder = async () => {
    setError(null);
    try {
      const canonical = await invoke<string>("workspace_open_folder", {
        path: folderInput.trim(),
      });
      setFolderInput(canonical);
      setOpened(true);
      try {
        window.localStorage.setItem(FOLDER_KEY, canonical);
      } catch {
        // Storage is optional.
      }
    } catch (e) {
      setError(errorText(e));
    }
  };

  const startAgent = async (preset: PresetId) => {
    setMenuOpen(false);
    setError(null);
    try {
      const info = await invoke<SessionInfo>("workspace_start", {
        folder: folderInput.trim(),
        preset,
      });
      setSelectedId(info.id);
    } catch (e) {
      setError(errorText(e));
    }
    await refresh();
  };

  const selected = sessions.find((s) => s.id === selectedId);
  const selectedState = selected?.state;

  useEffect(() => {
    // A pending "Confirm remove" is void once the selection or its state changes.
    setConfirming(false);
  }, [selectedId, selectedState]);

  const stop = async () => {
    if (!selected) return;
    setError(null);
    try {
      await invoke("workspace_stop", { id: selected.id });
    } catch (e) {
      setError(errorText(e));
    }
    await refresh();
  };

  const remove = async () => {
    if (!selected) return;
    setConfirming(false);
    setError(null);
    try {
      await invoke("workspace_remove", { id: selected.id });
    } catch (e) {
      setError(errorText(e));
    }
    setSelectedId(undefined);
    await refresh();
  };

  const agents: RosterAgent[] = useMemo(
    () =>
      sessions.map((s) => {
        const activity = activityOf(s);
        return {
          id: s.id,
          kind: KIND[s.preset],
          name: s.label,
          activity,
          group: stateGroup(activity),
          lastText:
            s.state === "running"
              ? s.folder
              : `Ended${s.exit_code === null ? "" : ` with code ${s.exit_code}`}`,
          lastTime: s.started_at_ms,
          eventCount: 0,
          stale: false,
        };
      }),
    [sessions],
  );

  const showMain = opened || sessions.length > 0;

  return (
    <main className="colmena-workspace">
      <header className="colmena-workspace-header">
        <label>
          Project folder{" "}
          <input
            type="text"
            value={folderInput}
            onChange={(e) => setFolderInput(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void openFolder();
            }}
            size={50}
          />
        </label>
        <button type="button" onClick={() => void openFolder()}>
          Open
        </button>
        <button type="button" onClick={onBack}>
          Back
        </button>
        <p>
          Early version: agents run in terminals here. Tasks, worktrees and the
          live office come later.
        </p>
      </header>
      {error ? <p role="alert">{error}</p> : null}
      {showMain ? (
        <div className="colmena-workspace-body">
          <aside className="colmena-workspace-side">
            <div>
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={menuOpen}
                disabled={!opened}
                onClick={() => setMenuOpen((v) => !v)}
              >
                New agent
              </button>
              {menuOpen ? (
                <ul role="menu">
                  {PRESETS.map((p) => (
                    <li key={p.id} role="none">
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => void startAgent(p.id)}
                      >
                        {p.label}
                      </button>
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
            {sessions.length > 0 ? (
            <AgentRoster
              agents={agents}
              selectedId={selectedId}
              onSelect={(id) => {
                setSelectedId(id);
                setConfirming(false);
              }}
              now={now}
            />
            ) : null}
          </aside>
          <section className="colmena-workspace-main">
            {selected ? (
              <>
                <div className="colmena-workspace-actions">
                  <strong>{selected.label}</strong>
                  {selected.state === "running" ? (
                    <button type="button" onClick={() => void stop()}>
                      Stop
                    </button>
                  ) : null}
                  {selected.state === "running" && confirming ? (
                    <>
                      <button type="button" onClick={() => void remove()}>
                        Confirm remove
                      </button>
                      <button type="button" onClick={() => setConfirming(false)}>
                        Cancel
                      </button>
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() =>
                        selected.state === "running"
                          ? setConfirming(true)
                          : void remove()
                      }
                    >
                      Remove
                    </button>
                  )}
                </div>
                <SessionTerminal
                  key={selected.id}
                  id={selected.id}
                  exited={
                    selected.state === "exited"
                      ? { code: selected.exit_code }
                      : undefined
                  }
                />
              </>
            ) : sessions.length === 0 ? (
              <p>No agents yet. Use New agent.</p>
            ) : (
              <p>Select an agent to see its terminal.</p>
            )}
          </section>
        </div>
      ) : (
        <p>Open a project folder to start agents.</p>
      )}
    </main>
  );
}

function SessionTerminal({
  id,
  exited,
}: {
  id: string;
  exited?: { code: number | null };
}) {
  const idRef = useRef(id);
  idRef.current = id;
  // True from a replay frame until the next live data frame. xterm answers
  // the cursor-position queries that stay in the replay; those answers are
  // not keystrokes and must not reach the child.
  const replayingRef = useRef(false);

  const subscribe = useCallback(
    (
      onChunk: (bytes: Uint8Array, replay: boolean) => void,
      onReset: () => void,
    ) => {
      let cancelled = false;
      const open = () => {
        const channel = new Channel<ArrayBuffer>();
        channel.onmessage = (raw) => {
          if (cancelled) return;
          const frame = decodeFrame(raw);
          if (!frame) return;
          if (frame.kind === "replay") {
            replayingRef.current = true;
            onChunk(frame.bytes, true);
          } else if (frame.kind === "data") {
            replayingRef.current = false;
            onChunk(frame.bytes, false);
          } else if (frame.kind === "overflow") {
            replayingRef.current = false;
            onReset();
            open();
          }
          // "exited" is reflected by the session list.
        };
        void invoke("term_open", { id, onOutput: channel }).catch(() => {});
      };
      open();
      return () => {
        cancelled = true;
      };
    },
    [id],
  );

  const write = useCallback((data: string) => {
    if (replayingRef.current && CURSOR_REPORT.test(data)) {
      return;
    }
    void invoke("term_write", { id: idRef.current, data }).catch(() => {});
  }, []);

  const onResize = useCallback((cols: number, rows: number) => {
    void invoke("term_resize", { id: idRef.current, cols, rows }).catch(
      () => {},
    );
  }, []);

  return (
    <TerminalView
      subscribe={subscribe}
      write={write}
      onResize={onResize}
      exited={exited}
    />
  );
}
