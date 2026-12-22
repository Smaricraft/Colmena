import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import { useEffect, useRef } from "react";
import "./TerminalView.css";

export type TerminalViewProps = {
  subscribe: (
    onChunk: (bytes: Uint8Array, replay: boolean) => void,
    onReset: () => void,
  ) => () => void;
  write: (data: string) => void;
  onResize: (cols: number, rows: number) => void;
  exited?: { code: number | null };
};

const PENDING_CAP = 1_048_576;
const QUEUE_CAP = 8_388_608;
const PASTE_MAX = 16_000;
const MIN_COLS = 20;
const MAX_COLS = 500;
const MIN_ROWS = 5;
const MAX_ROWS = 200;
const RESIZE_DEBOUNCE_MS = 100;

function clampSize(cols: number, rows: number): { cols: number; rows: number } {
  return {
    cols: Math.min(MAX_COLS, Math.max(MIN_COLS, cols)),
    rows: Math.min(MAX_ROWS, Math.max(MIN_ROWS, rows)),
  };
}

function sendPaste(write: (data: string) => void, text: string) {
  if (text.length <= PASTE_MAX) {
    write(text);
    return;
  }
  let i = 0;
  while (i < text.length) {
    const end = Math.min(text.length, i + PASTE_MAX);
    let sliceEnd = end;
    if (
      sliceEnd < text.length &&
      text.charCodeAt(sliceEnd - 1) >= 0xd800 &&
      text.charCodeAt(sliceEnd - 1) <= 0xdbff &&
      text.charCodeAt(sliceEnd) >= 0xdc00 &&
      text.charCodeAt(sliceEnd) <= 0xdfff
    ) {
      sliceEnd -= 1;
    }
    write(text.slice(i, sliceEnd));
    i = sliceEnd;
  }
}

export function TerminalView({
  subscribe,
  write,
  onResize,
  exited,
}: TerminalViewProps) {
  const hostRef = useRef<HTMLDivElement>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const writeRef = useRef(write);
  const onResizeRef = useRef(onResize);
  const exitedRef = useRef(exited);
  const subscribeRef = useRef(subscribe);
  const replayPendingRef = useRef(0);

  writeRef.current = write;
  onResizeRef.current = onResize;
  exitedRef.current = exited;
  subscribeRef.current = subscribe;

  const resizeCleanupRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) {
      return;
    }

    if (!terminalRef.current) {
      const terminal = new Terminal({ allowProposedApi: false });
      const fitAddon = new FitAddon();
      terminal.loadAddon(fitAddon);
      terminal.open(host);
      terminalRef.current = terminal;
      fitRef.current = fitAddon;

      terminal.onData((data) => {
        if (exitedRef.current || replayPendingRef.current > 0) {
          return;
        }
        sendPaste((chunk) => writeRef.current(chunk), data);
      });

      terminal.onBinary((data) => {
        if (exitedRef.current || replayPendingRef.current > 0) {
          return;
        }
        writeRef.current(data);
      });

      let resizeTimer: ReturnType<typeof setTimeout> | undefined;

      function measureAndResize() {
        fitAddon.fit();
        const dims = fitAddon.proposeDimensions() ?? {
          cols: terminal.cols,
          rows: terminal.rows,
        };
        const clamped = clampSize(dims.cols, dims.rows);
        terminal.resize(clamped.cols, clamped.rows);
        onResizeRef.current(clamped.cols, clamped.rows);
      }

      function scheduleResize() {
        if (resizeTimer) {
          clearTimeout(resizeTimer);
        }
        resizeTimer = setTimeout(measureAndResize, RESIZE_DEBOUNCE_MS);
      }

      scheduleResize();
      const observer = new ResizeObserver(scheduleResize);
      observer.observe(host);
      resizeCleanupRef.current = () => {
        observer.disconnect();
        if (resizeTimer) {
          clearTimeout(resizeTimer);
        }
      };
    }

    const terminal = terminalRef.current;
    if (!terminal) {
      return;
    }

    let pendingBytes = 0;
    let queueBytes = 0;
    const queue: Array<{ bytes: Uint8Array; replay: boolean }> = [];
    let unsub: (() => void) | null = null;

    const onReset = () => {
      terminal.reset();
    };

    function flushQueue() {
      while (queue.length > 0 && pendingBytes < PENDING_CAP) {
        const next = queue.shift();
        if (!next) {
          break;
        }
        queueBytes -= next.bytes.byteLength;
        writeChunk(next.bytes, next.replay);
      }
    }

    function writeChunk(bytes: Uint8Array, replay: boolean) {
      if (replay) {
        replayPendingRef.current += 1;
      }
      pendingBytes += bytes.byteLength;
      terminal.write(bytes, () => {
        pendingBytes = Math.max(0, pendingBytes - bytes.byteLength);
        if (replay) {
          replayPendingRef.current = Math.max(0, replayPendingRef.current - 1);
        }
        flushQueue();
      });
    }

    function handleChunk(bytes: Uint8Array, replay: boolean) {
      if (pendingBytes >= PENDING_CAP || queue.length > 0) {
        queue.push({ bytes, replay });
        queueBytes += bytes.byteLength;
        if (queueBytes > QUEUE_CAP) {
          queue.length = 0;
          queueBytes = 0;
          pendingBytes = 0;
          replayPendingRef.current = 0;
          onReset();
          unsub?.();
          unsub = subscribeRef.current(handleChunk, onReset);
        }
        return;
      }
      writeChunk(bytes, replay);
    }

    unsub = subscribeRef.current(handleChunk, onReset);

    return () => {
      unsub?.();
    };
  }, [subscribe]);

  useEffect(
    () => () => {
      resizeCleanupRef.current?.();
      resizeCleanupRef.current = null;
      terminalRef.current?.dispose();
      terminalRef.current = null;
      fitRef.current = null;
    },
    [],
  );

  const exitLine =
    exited === undefined
      ? null
      : exited.code === null
        ? "Process ended"
        : `Process exited with code ${exited.code}`;

  return (
    <div className="colmena-office-terminal-view" data-testid="terminal-view">
      <div
        ref={hostRef}
        className="colmena-office-terminal-host"
        aria-disabled={exited ? "true" : undefined}
      />
      {exitLine ? (
        <p className="colmena-office-terminal-exit">{exitLine}</p>
      ) : null}
    </div>
  );
}