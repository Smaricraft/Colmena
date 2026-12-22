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

function unquoteGitPath(quoted: string): string {
  if (!quoted.startsWith('"') || !quoted.endsWith('"')) {
    return quoted;
  }
  const inner = quoted.slice(1, -1);
  let out = "";
  for (let i = 0; i < inner.length; i += 1) {
    const ch = inner[i];
    if (ch === "\\" && i + 1 < inner.length) {
      const next = inner[i + 1];
      if (next === "n") {
        out += "\n";
        i += 1;
      } else if (next === "t") {
        out += "\t";
        i += 1;
      } else if (next === "r") {
        out += "\r";
        i += 1;
      } else if (next === "\\" || next === '"') {
        out += next;
        i += 1;
      } else {
        out += ch;
      }
    } else {
      out += ch;
    }
  }
  return out;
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
  const space = line.indexOf(" ", start);
  const end = space === -1 ? line.length : space;
  return { path: line.slice(start, end), next: end };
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
    } = {
      activeFile: null,
      hunk: null,
      pendingOldPath: undefined,
      pendingNewPath: undefined,
      pendingGitPath: undefined,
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
    }

    function ensureFile(path: string) {
      if (files.length >= MAX_FILES) {
        cut = true;
        return false;
      }
      flushFile();
      state.activeFile = { path, hunks: [] };
      state.hunk = null;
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
        state.pendingOldPath = pathFromGitLine(line);
        if (
          state.activeFile &&
          state.pendingOldPath &&
          state.pendingNewPath === undefined
        ) {
          state.activeFile.path = state.pendingOldPath;
        }
        continue;
      }
      if (line.startsWith("+++ ")) {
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
      const cutLine: DiffLine = { kind: "meta", text: CUT_META };
      if (files.length < MAX_FILES) {
        files.push({
          path: "",
          hunks: [{ header: "", lines: [cutLine] }],
        });
      } else {
        const last = files.at(-1);
        if (last) {
          const hunk = last.hunks.at(-1) ?? { header: "", lines: [] };
          if (!last.hunks.includes(hunk)) {
            last.hunks.push(hunk);
          }
          hunk.lines.push(cutLine);
        }
      }
    }

    return files;
  } catch {
    return [];
  }
}