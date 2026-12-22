export type DiffLineKind = "add" | "del" | "ctx" | "meta";

export type DiffLine = {
  kind: DiffLineKind;
  text: string;
};

export type DiffHunk = {
  header: string;
  lines: DiffLine[];
};

export type DiffFileView = {
  path: string;
  hunks: DiffHunk[];
};

const MAX_FILES = 500;
const MAX_LINES = 20_000;
const CUT_META = "Diff cut here";

function appendUtf8(bytes: number[], text: string) {
  const encoded = new TextEncoder().encode(text);
  for (const byte of encoded) {
    bytes.push(byte);
  }
}

function unquoteGitPath(quoted: string): string {
  if (!quoted.startsWith('"') || !quoted.endsWith('"')) {
    return quoted;
  }
  const inner = quoted.slice(1, -1);
  const bytes: number[] = [];
  for (let i = 0; i < inner.length; i += 1) {
    const ch = inner[i];
    if (ch === "\\" && i + 1 < inner.length) {
      const next = inner[i + 1];
      if (next === "n") {
        bytes.push(0x0a);
        i += 1;
      } else if (next === "t") {
        bytes.push(0x09);
        i += 1;
      } else if (next === "r") {
        bytes.push(0x0d);
        i += 1;
      } else if (next === "a") {
        bytes.push(0x07);
        i += 1;
      } else if (next === "b") {
        bytes.push(0x08);
        i += 1;
      } else if (next === "f") {
        bytes.push(0x0c);
        i += 1;
      } else if (next === "v") {
        bytes.push(0x0b);
        i += 1;
      } else if (next === "\\" || next === '"') {
        bytes.push(next.charCodeAt(0));
        i += 1;
      } else if (next >= "0" && next <= "7") {
        let oct = next;
        let j = i + 2;
        while (
          j < inner.length &&
          j < i + 4 &&
          inner[j] >= "0" &&
          inner[j] <= "7"
        ) {
          oct += inner[j];
          j += 1;
        }
        bytes.push(parseInt(oct, 8) & 0xff);
        i = j - 1;
      } else {
        appendUtf8(bytes, ch);
      }
    } else {
      appendUtf8(bytes, ch);
    }
  }
  return new TextDecoder("utf-8", { fatal: false }).decode(new Uint8Array(bytes));
}

function stripPrefix(side: string): string {
  let normalized = side.trim();
  if (normalized.startsWith('"')) {
    normalized = unquoteGitPath(normalized);
  }
  const match = /^[ab]\/(.*)$/.exec(normalized);
  if (!match) {
    return unquoteGitPath(side);
  }
  return unquoteGitPath(match[1]);
}

function readGitPathToken(line: string, start: number): { path: string; next: number } | null {
  if (line[start] === '"') {
    let i = start + 1;
    while (i < line.length) {
      if (line[i] === "\\") {
        i += 2;
        continue;
      }
      if (line[i] === '"') {
        return {
          path: unquoteGitPath(line.slice(start, i + 1)),
          next: i + 1,
        };
      }
      i += 1;
    }
    return null;
  }
  const bMarker = line.indexOf(" b/", start);
  if (bMarker === -1) {
    return { path: line.slice(start), next: line.length };
  }
  return { path: line.slice(start, bMarker), next: bMarker };
}

function pathFromGitLine(line: string): string | undefined {
  const trimmed = line.trimEnd();
  if (trimmed.startsWith("+++ ")) {
    const rest = trimmed.slice(4);
    if (rest === "/dev/null") {
      return undefined;
    }
    return stripPrefix(rest.trim());
  }
  if (trimmed.startsWith("--- ")) {
    const rest = trimmed.slice(4);
    if (rest === "/dev/null") {
      return undefined;
    }
    return stripPrefix(rest.trim());
  }
  return undefined;
}

function pathFromDiffGit(line: string): string | undefined {
  const prefix = "diff --git ";
  if (!line.startsWith(prefix)) {
    return undefined;
  }
  let pos = prefix.length;
  const first = readGitPathToken(line, pos);
  if (!first) {
    return undefined;
  }
  pos = first.next;
  while (pos < line.length && line[pos] === " ") {
    pos += 1;
  }
  const second = readGitPathToken(line, pos);
  if (!second) {
    return undefined;
  }
  const raw = second.path;
  const normalized = raw.startsWith("b/") || raw.startsWith('"b/')
    ? raw
    : `b/${raw}`;
  return stripPrefix(normalized);
}

function appendCutMarker(files: DiffFileView[]) {
  const last = files.at(-1);
  if (!last) {
    return;
  }
  const cutLine: DiffLine = { kind: "meta", text: CUT_META };
  const hunk = last.hunks.at(-1) ?? { header: "", lines: [] };
  if (!last.hunks.includes(hunk)) {
    last.hunks.push(hunk);
  }
  hunk.lines.push(cutLine);
}

export function parseUnifiedDiff(text: string): DiffFileView[] {
  try {
    const rawLines = text.split("\n");
    const files: DiffFileView[] = [];
    let totalLines = 0;
    let cut = false;

    const state: {
      activeFile: DiffFileView | null;
      hunk: DiffHunk | null;
      pendingOldPath: string | undefined;
      pendingNewPath: string | undefined;
      pendingGitPath: string | undefined;
      inFilePreamble: boolean;
    } = {
      activeFile: null,
      hunk: null,
      pendingOldPath: undefined,
      pendingNewPath: undefined,
      pendingGitPath: undefined,
      inFilePreamble: true,
    };

    function flushFile() {
      const active = state.activeFile;
      if (active && (active.hunks.length > 0 || active.path)) {
        files.push(active);
      }
      state.activeFile = null;
      state.hunk = null;
      state.pendingOldPath = undefined;
      state.pendingNewPath = undefined;
      state.pendingGitPath = undefined;
      state.inFilePreamble = true;
    }

    function ensureFile(path: string) {
      if (files.length >= MAX_FILES) {
        cut = true;
        return false;
      }
      flushFile();
      state.activeFile = { path, hunks: [] };
      state.hunk = null;
      state.inFilePreamble = true;
      return true;
    }

    function pushLine(kind: DiffLineKind, lineText: string) {
      if (cut || totalLines >= MAX_LINES) {
        cut = true;
        return;
      }
      const active = state.activeFile;
      if (!active) {
        return;
      }
      if (!state.hunk) {
        state.hunk = { header: "", lines: [] };
        active.hunks.push(state.hunk);
      }
      state.hunk.lines.push({ kind, text: lineText });
      totalLines += 1;
    }

    for (const line of rawLines) {
      if (cut && totalLines >= MAX_LINES) {
        break;
      }
      if (line.startsWith("diff --git ")) {
        state.pendingGitPath = pathFromDiffGit(line);
        const p = state.pendingGitPath ?? "unknown";
        if (!ensureFile(p)) {
          break;
        }
        continue;
      }
      if (line.startsWith("--- ")) {
        if (state.inFilePreamble) {
          state.pendingOldPath = pathFromGitLine(line);
          if (
            state.activeFile &&
            state.pendingOldPath &&
            state.pendingNewPath === undefined
          ) {
            state.activeFile.path = state.pendingOldPath;
          }
        } else {
          pushLine("del", line);
        }
        continue;
      }
      if (line.startsWith("+++ ")) {
        if (state.inFilePreamble) {
          state.pendingNewPath = pathFromGitLine(line);
          if (state.activeFile) {
            if (state.pendingNewPath) {
              state.activeFile.path = state.pendingNewPath;
            } else if (state.pendingOldPath) {
              state.activeFile.path = state.pendingOldPath;
            } else if (state.pendingGitPath) {
              state.activeFile.path = state.pendingGitPath;
            }
          }
        } else {
          pushLine("add", line);
        }
        continue;
      }
      if (line.startsWith("@@")) {
        if (!state.activeFile) {
          if (
            !ensureFile(
              state.pendingGitPath ??
                state.pendingNewPath ??
                state.pendingOldPath ??
                "unknown",
            )
          ) {
            break;
          }
        }
        state.inFilePreamble = false;
        state.hunk = { header: line, lines: [] };
        state.activeFile!.hunks.push(state.hunk);
        continue;
      }
      if (line.startsWith("Binary files ") && line.endsWith(" differ")) {
        if (!state.activeFile) {
          if (
            !ensureFile(
              state.pendingGitPath ??
                state.pendingNewPath ??
                state.pendingOldPath ??
                "unknown",
            )
          ) {
            break;
          }
        }
        pushLine("meta", line);
        continue;
      }
      if (!state.activeFile) {
        continue;
      }
      if (line.startsWith("+") && !line.startsWith("+++")) {
        pushLine("add", line);
      } else if (line.startsWith("-") && !line.startsWith("---")) {
        pushLine("del", line);
      } else if (line.startsWith(" ")) {
        pushLine("ctx", line);
      } else if (line.length > 0) {
        pushLine("meta", line);
      }
    }

    flushFile();

    if (cut) {
      appendCutMarker(files);
    }

    return files;
  } catch {
    return [];
  }
}