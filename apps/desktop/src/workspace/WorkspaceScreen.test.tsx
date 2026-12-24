import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App";
import type { SessionInfo } from "./types";

type Handler = (args: Record<string, unknown>) => unknown;
const handlers: Record<string, Handler> = {};
const calls: Array<{ cmd: string; args: Record<string, unknown> }> = [];

vi.mock("@tauri-apps/api/core", () => {
  class Channel {
    onmessage: ((data: ArrayBuffer) => void) | undefined;
  }
  return {
    Channel,
    invoke: vi.fn((cmd: string, args: Record<string, unknown> = {}) => {
      calls.push({ cmd, args });
      const h = handlers[cmd];
      if (!h) return Promise.resolve(undefined);
      try {
        return Promise.resolve(h(args));
      } catch (e) {
        return Promise.reject(e);
      }
    }),
  };
});

const terminalProps: { current: Record<string, unknown> | null } = {
  current: null,
};

vi.mock("@colmena/office", async (importOriginal) => {
  const actual = await importOriginal<typeof import("@colmena/office")>();
  return {
    ...actual,
    TerminalView: (props: {
      subscribe: (
        c: (b: Uint8Array, r: boolean) => void,
        r: () => void,
      ) => () => void;
      write: (d: string) => void;
      exited?: { code: number | null };
    }) => {
      terminalProps.current = props as unknown as Record<string, unknown>;
      return (
        <div data-testid="terminal" data-exited={props.exited?.code ?? "none"} />
      );
    },
  };
});

function session(over: Partial<SessionInfo> = {}): SessionInfo {
  return {
    id: "a1",
    preset: "shell",
    label: "PowerShell",
    folder: "C:\\proj",
    started_at_ms: Date.now(),
    state: "running",
    exit_code: null,
    stopped_by_user: false,
    ...over,
  };
}

let list: SessionInfo[];

beforeEach(() => {
  calls.length = 0;
  list = [];
  window.localStorage.clear();
  for (const k of Object.keys(handlers)) delete handlers[k];
  handlers.app_info = () => ({ name: "Colmena", version: "0.1.0" });
  handlers.workspace_list = () => list;
  handlers.workspace_open_folder = (a) => a.path;
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

async function enter() {
  render(<App />);
  fireEvent.click(screen.getByRole("button", { name: "Open the workspace" }));
  await screen.findByLabelText(/Project folder/);
}

async function openFolder(path = "C:\\proj") {
  fireEvent.change(screen.getByLabelText(/Project folder/), {
    target: { value: path },
  });
  fireEvent.click(screen.getByRole("button", { name: "Open" }));
  await screen.findByRole("button", { name: "New agent" });
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "New agent" })).toBeEnabled(),
  );
}

describe("c174", () => {
  it("c174_workspace_button_opens", async () => {
    await enter();
    expect(screen.getByRole("button", { name: "Open" })).toBeInTheDocument();
    expect(
      screen.getByText(/Early version: agents run in terminals here/),
    ).toBeInTheDocument();
  });

  it("c174_back_returns_home", async () => {
    await enter();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(
      await screen.findByRole("button", { name: "Open the workspace" }),
    ).toBeInTheDocument();
  });

  it("c174_folder_prefilled", async () => {
    window.localStorage.setItem("colmena.workspace.folder", "C:\\last");
    await enter();
    expect(screen.getByLabelText(/Project folder/)).toHaveValue("C:\\last");
  });

  it("stores the canonical folder after a successful open", async () => {
    handlers.workspace_open_folder = () => "C:\\canon";
    await enter();
    await openFolder("C:\\x");
    expect(window.localStorage.getItem("colmena.workspace.folder")).toBe(
      "C:\\canon",
    );
  });
});

describe("c177", () => {
  it("c177_roster_from_list", async () => {
    list = [
      session({ id: "a", label: "PowerShell" }),
      session({ id: "b", label: "PowerShell 2" }),
    ];
    await enter();
    await openFolder();
    await waitFor(() => expect(screen.getAllByTestId("roster-agent")).toHaveLength(2));
    expect(screen.getByText("PowerShell 2")).toBeInTheDocument();
  });

  it("c177_status_mapping", async () => {
    list = [
      session({ id: "a", label: "A" }),
      session({ id: "b", label: "B", state: "exited", exit_code: 0 }),
      session({ id: "c", label: "C", state: "exited", exit_code: 3 }),
      session({ id: "d", label: "D", state: "exited", exit_code: null }),
    ];
    await enter();
    await openFolder();
    await waitFor(() => expect(screen.getAllByTestId("roster-agent")).toHaveLength(4));
    const act = (id: string) =>
      document.querySelector(`[data-agent-id="${id}"]`)?.getAttribute("data-activity");
    expect(act("a")).toBe("running");
    expect(act("b")).toBe("idle");
    expect(act("c")).toBe("failed");
    expect(act("d")).toBe("failed");
  });

  it("c177_new_agent_selects", async () => {
    handlers.workspace_start = () => {
      list = [session({ id: "n1", label: "Claude Code", preset: "claude" })];
      return list[0];
    };
    await enter();
    await openFolder();
    fireEvent.click(screen.getByRole("button", { name: "New agent" }));
    expect(screen.getAllByRole("menuitem").map((e) => e.textContent)).toEqual([
      "Claude Code",
      "Grok Build",
      "OpenCode",
      "PowerShell",
    ]);
    fireEvent.click(screen.getByRole("menuitem", { name: "Claude Code" }));
    await screen.findByTestId("terminal");
    expect(calls.find((c) => c.cmd === "workspace_start")?.args).toEqual({
      folder: "C:\\proj",
      preset: "claude",
    });
    expect(
      document.querySelector('[data-agent-id="n1"]')?.getAttribute("aria-pressed"),
    ).toBe("true");
  });

  it("c177_error_alert", async () => {
    handlers.workspace_start = () => {
      throw "Claude Code was not found on PATH. Install it, or start it from PowerShell.";
    };
    await enter();
    await openFolder();
    fireEvent.click(screen.getByRole("button", { name: "New agent" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Claude Code" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Claude Code was not found on PATH",
    );
  });

  it("shows the folder error from open", async () => {
    handlers.workspace_open_folder = () => {
      throw "Folder not found";
    };
    await enter();
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Folder not found");
  });

  it("c177_stop_and_remove", async () => {
    list = [session({ id: "s1" })];
    handlers.workspace_stop = () => {
      list = [session({ id: "s1", state: "exited", exit_code: 1 })];
    };
    handlers.workspace_remove = () => {
      list = [];
    };
    await enter();
    await openFolder();
    fireEvent.click(await screen.findByTestId("roster-agent"));
    fireEvent.click(await screen.findByRole("button", { name: "Stop" }));
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: "Stop" })).toBeNull(),
    );
    expect(screen.getByTestId("terminal")).toHaveAttribute("data-exited", "1");
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(screen.queryByTestId("roster-agent")).toBeNull());
    expect(calls.some((c) => c.cmd === "workspace_remove")).toBe(true);
  });

  it("c177_remove_confirms_running", async () => {
    list = [session({ id: "s1" })];
    handlers.workspace_remove = () => {
      list = [];
    };
    await enter();
    await openFolder();
    fireEvent.click(await screen.findByTestId("roster-agent"));
    fireEvent.click(await screen.findByRole("button", { name: "Remove" }));
    expect(calls.some((c) => c.cmd === "workspace_remove")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.getByRole("button", { name: "Remove" })).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "workspace_remove")).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm remove" }));
    await waitFor(() =>
      expect(calls.some((c) => c.cmd === "workspace_remove")).toBe(true),
    );
  });

  it("c177_remove_selected_clears_view", async () => {
    list = [session({ id: "s1", state: "exited", exit_code: 0 })];
    handlers.workspace_remove = () => {
      list = [];
    };
    await enter();
    await openFolder();
    fireEvent.click(await screen.findByTestId("roster-agent"));
    await screen.findByTestId("terminal");
    fireEvent.click(screen.getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(screen.queryByTestId("terminal")).toBeNull());
  });

  it("c177_stopped_by_user_is_idle", async () => {
    list = [session({ id: "s1", state: "exited", exit_code: 1, stopped_by_user: true })];
    await enter();
    await openFolder();
    const el = await screen.findByTestId("roster-agent");
    expect(el.getAttribute("data-activity")).toBe("idle");
  });

  it("c177_empty_states", async () => {
    await enter();
    expect(
      screen.getByText("Open a project folder to start agents."),
    ).toBeInTheDocument();
    await openFolder();
    expect(screen.getByText("No agents yet. Use New agent.")).toBeInTheDocument();
  });

  it("c177_polls_every_second", async () => {
    vi.useFakeTimers();
    try {
      render(<App />);
      fireEvent.click(screen.getByRole("button", { name: "Open the workspace" }));
      const count = () => calls.filter((c) => c.cmd === "workspace_list").length;
      await act(async () => {
        await vi.advanceTimersByTimeAsync(10);
      });
      const before = count();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(3000);
      });
      expect(count() - before).toBe(3);
    } finally {
      vi.useRealTimers();
    }
  });

  it("c177_overflow_reopens", async () => {
    list = [session({ id: "s1" })];
    await enter();
    await openFolder();
    fireEvent.click(await screen.findByTestId("roster-agent"));
    await screen.findByTestId("terminal");

    const onChunk = vi.fn();
    const onReset = vi.fn();
    const props = terminalProps.current as unknown as {
      subscribe: (
        c: (b: Uint8Array, r: boolean) => void,
        r: () => void,
      ) => () => void;
    };
    act(() => {
      props.subscribe(onChunk, onReset);
    });
    const opens = () => calls.filter((c) => c.cmd === "term_open");
    expect(opens()).toHaveLength(1);
    const channel = opens()[0].args.onOutput as {
      onmessage: (d: ArrayBuffer) => void;
    };
    channel.onmessage(new Uint8Array([0, 104]).buffer);
    expect(onChunk).toHaveBeenCalledWith(new Uint8Array([104]), true);
    channel.onmessage(new Uint8Array([3]).buffer);
    expect(onReset).toHaveBeenCalled();
    expect(opens()).toHaveLength(2);
    expect(opens()[1].args.id).toBe("s1");
  });

  it("c177_replay_dsr_answer_dropped", async () => {
    list = [session({ id: "s1" })];
    await enter();
    await openFolder();
    fireEvent.click(await screen.findByTestId("roster-agent"));
    await screen.findByTestId("terminal");
    const props = terminalProps.current as unknown as {
      subscribe: (
        c: (b: Uint8Array, r: boolean) => void,
        r: () => void,
      ) => () => void;
      write: (d: string) => void;
    };
    act(() => {
      props.subscribe(vi.fn(), vi.fn());
    });
    const channel = calls.filter((c) => c.cmd === "term_open").at(-1)!.args
      .onOutput as { onmessage: (d: ArrayBuffer) => void };
    const writes = () => calls.filter((c) => c.cmd === "term_write");
    const before = writes().length;
    channel.onmessage(new Uint8Array([0, 27, 91, 54, 110]).buffer);
    props.write("\x1b[12;5R");
    expect(writes().length).toBe(before);
    props.write("ls");
    expect(writes().length).toBe(before + 1);
    channel.onmessage(new Uint8Array([1, 104]).buffer);
    props.write("\x1b[12;5R");
    expect(writes().length).toBe(before + 2);
  });
});
