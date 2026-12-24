export type PresetId = "claude" | "grok" | "opencode" | "shell";

export type Preset = { id: PresetId; label: string };

/** Fixed presets (C-175). The user never types a command. */
export const PRESETS: readonly Preset[] = [
  { id: "claude", label: "Claude Code" },
  { id: "grok", label: "Grok Build" },
  { id: "opencode", label: "OpenCode" },
  { id: "shell", label: "PowerShell" },
];

export type SessionInfo = {
  id: string;
  preset: PresetId;
  label: string;
  folder: string;
  started_at_ms: number;
  state: "running" | "exited";
  exit_code: number | null;
  stopped_by_user: boolean;
};

export const FOLDER_KEY = "colmena.workspace.folder";
