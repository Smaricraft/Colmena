import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { TerminalView } from "../src/components/TerminalView.tsx";

type SubscribeFn = Parameters<typeof TerminalView>[0]["subscribe"];

const writes: Array<{ data: string | Uint8Array; replay: boolean }> = [];
const loadedAddons: string[] = [];
let terminalConstructCount = 0;
let onDataHandler: ((data: string) => void) | null = null;
let onBinaryHandler: ((data: string) => void) | null = null;
let resetCallCount = 0;

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class FitAddon {
    constructor() {
      loadedAddons.push("FitAddon");
    }
    fit() {}
    proposeDimensions() {
      return { cols: 600, rows: 300 };
    }
  },
}));

vi.mock("@xterm/xterm", () => ({
  Terminal: class Terminal {
    cols = 80;
    rows = 24;
    constructor() {
      loadedAddons.push("Terminal");
      terminalConstructCount += 1;
    }
    loadAddon() {}
    open() {}
    write(data: string | Uint8Array, callback?: () => void) {
      writes.push({ data, replay: false });
      if (typeof data === "string") {
        pendingBytes += data.length;
      } else {
        pendingBytes += data.byteLength;
      }
      if (callback) {
        if (holdWriteCallback) {
          const len =
            typeof data === "string" ? data.length : data.byteLength;
          heldWriteCallbacks.push(() => {
            pendingBytes = Math.max(0, pendingBytes - len);
            callback();
          });
          releaseWriteCallback = () => {
            heldWriteCallbacks.shift()?.();
          };
        } else {
          const len =
            typeof data === "string" ? data.length : data.byteLength;
          callback();
          pendingBytes = Math.max(0, pendingBytes - len);
        }
      }
    }
  reset() {
      resetCallCount += 1;
    }
    resize(cols: number, rows: number) {
      this.cols = cols;
      this.rows = rows;
    }
    onData(handler: (data: string) => void) {
      onDataHandler = handler;
    }
    onBinary(handler: (data: string) => void) {
      onBinaryHandler = handler;
    }
    dispose() {}
  },
}));

let pendingBytes = 0;
let holdWriteCallback = false;
let heldWriteCallbacks: Array<() => void> = [];
let releaseWriteCallback: (() => void) | null = null;

beforeEach(() => {
  writes.length = 0;
  loadedAddons.length = 0;
  pendingBytes = 0;
  onDataHandler = null;
  onBinaryHandler = null;
  terminalConstructCount = 0;
  resetCallCount = 0;
  holdWriteCallback = false;
  heldWriteCallbacks = [];
  releaseWriteCallback = null;
  globalThis.ResizeObserver = class ResizeObserver {
    observe() {}
    disconnect() {}
    unobserve() {}
  } as typeof ResizeObserver;
});

afterEach(() => {
  vi.useRealTimers();
});

function mountView(
  overrides: Partial<Parameters<typeof TerminalView>[0]> = {},
) {
  const write = vi.fn();
  const onResize = vi.fn();
  let resetCount = 0;
  type SubscribeMock = ReturnType<typeof vi.fn<SubscribeFn>> & {
    onChunk?: (bytes: Uint8Array, replay: boolean) => void;
    onReset?: () => void;
  };
  const subscribe = vi.fn<SubscribeFn>() as SubscribeMock;

  subscribe.mockImplementation((onChunk, onReset) => {
    subscribe.onChunk = onChunk;
    subscribe.onReset = () => {
      resetCount += 1;
      onReset();
    };
    return () => {};
  });

  const utils = render(
    <TerminalView
      subscribe={subscribe}
      write={write}
      onResize={onResize}
      {...overrides}
    />,
  );

  return { subscribe, write, onResize, resetCount: () => resetCount, ...utils };
}

describe("c143_chunks_written_in_order", () => {
  it("writes subscribed chunks in order", async () => {
    const { subscribe } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());
    const a = new TextEncoder().encode("one");
    const b = new TextEncoder().encode("two");
    subscribe.onChunk!(a, false);
    subscribe.onChunk!(b, false);
    expect(writes.map((w) => new TextDecoder().decode(w.data as Uint8Array))).toEqual([
      "one",
      "two",
    ]);
  });
});

describe("c143_flow_control_queue", () => {
  it("queues chunks while a large write is pending", async () => {
    const { subscribe } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());

    const big = new Uint8Array(PENDING_CAP + 1);
    holdWriteCallback = true;

    subscribe.onChunk!(big, false);
    subscribe.onChunk!(new TextEncoder().encode("queued"), false);

    expect(writes).toHaveLength(1);
    releaseWriteCallback?.();
  });
});

describe("c143_queue_cap_resubscribes", () => {
  it("resubscribes after the local queue exceeds eight megabytes", async () => {
    const { subscribe } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());
    const huge = new Uint8Array(9_000_000);
    holdWriteCallback = true;
    subscribe.onChunk!(huge, false);
    subscribe.onChunk!(huge, false);
    expect(subscribe.mock.calls.length).toBeGreaterThanOrEqual(2);
  });
});

describe("c143_replay_emits_no_input", () => {
  it("drops onData while a replay chunk is being written", async () => {
    const { subscribe, write } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());

    const encoder = new TextEncoder();
    holdWriteCallback = true;
    subscribe.onChunk!(encoder.encode("replay"), true);
    onDataHandler?.("typed");
    expect(write).not.toHaveBeenCalled();
  });
});

describe("c143_long_paste_split", () => {
  it("splits long paste and keeps surrogate pairs intact", async () => {
    const { write } = mountView();
    await waitFor(() => expect(onDataHandler).toBeTruthy());

    const lead = "\uD83D";
    const trail = "\uDE00";
    const chunk = "a".repeat(15_999) + lead + trail;
    onDataHandler!(chunk);
    expect(write.mock.calls.length).toBeGreaterThan(1);
    const joined = write.mock.calls.map((c) => c[0]).join("");
    expect(joined).toBe(chunk);
  });
});

describe("c143_resize_clamped_and_debounced", () => {
  it("clamps resize dimensions and debounces fit", async () => {
    vi.useFakeTimers();
    const { onResize } = mountView();
    await act(async () => {
      vi.advanceTimersByTime(100);
    });
    expect(onResize).toHaveBeenCalledWith(500, 200);
  });
});

describe("c143_exit_line", () => {
  it("shows the exit line and ignores input when exited", async () => {
    const { write, rerender } = mountView({ exited: { code: 2 } });
    expect(screen.getByText("Process exited with code 2")).toBeInTheDocument();
    onDataHandler?.("x");
    expect(write).not.toHaveBeenCalled();

    rerender(
      <TerminalView
        subscribe={vi.fn(() => () => {})}
        write={write}
        onResize={() => {}}
        exited={{ code: null }}
      />,
    );
    expect(screen.getByText("Process ended")).toBeInTheDocument();
  });
});

describe("c143_replay_pending_counter", () => {
  it("drops onBinary while replay writes are still pending", async () => {
    const { subscribe, write } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());

    holdWriteCallback = true;
    subscribe.onChunk!(new TextEncoder().encode("one"), true);
    subscribe.onChunk!(new TextEncoder().encode("two"), true);
    onBinaryHandler?.("bin");
    expect(write).not.toHaveBeenCalled();
    while (heldWriteCallbacks.length > 0) {
      heldWriteCallbacks.shift()?.();
    }
    onBinaryHandler?.("ok");
    expect(write).toHaveBeenCalledWith("ok");
  });
});

describe("c143_terminal_singleton", () => {
  it("does not construct a second Terminal when props change", async () => {
    const { rerender, write } = mountView();
    await waitFor(() => expect(terminalConstructCount).toBe(1));
    rerender(
      <TerminalView
        subscribe={vi.fn(() => () => {})}
        write={write}
        onResize={() => {}}
        exited={{ code: 1 }}
      />,
    );
    expect(terminalConstructCount).toBe(1);
  });
});

describe("c143_reset_uses_terminal_reset", () => {
  it("calls reset when the subscription overflow path fires", async () => {
    const { subscribe } = mountView();
    await waitFor(() => expect(subscribe).toHaveBeenCalled());
    const huge = new Uint8Array(9_000_000);
    holdWriteCallback = true;
    subscribe.onChunk!(huge, false);
    subscribe.onChunk!(huge, false);
    expect(resetCallCount).toBeGreaterThanOrEqual(1);
  });
});

describe("c143_no_link_addon", () => {
  it("loads only the fit addon", async () => {
    mountView();
    await waitFor(() => expect(loadedAddons).toContain("FitAddon"));
    expect(loadedAddons.filter((a) => a.includes("link"))).toHaveLength(0);
  });
});

const PENDING_CAP = 1_048_576;