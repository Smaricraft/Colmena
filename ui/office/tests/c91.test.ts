import { ESLint } from "eslint";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import * as office from "../src/index.ts";

const configPath = path.join(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
  "eslint.config.js",
);

describe("c91_package_exports", () => {
  const required = [
    "ACTIVITIES",
    "AGENT_KINDS",
    "EVENT_KINDS",
    "MESSAGE_KINDS",
    "GROUP_ORDER",
    "activityLabel",
    "agentKindLabel",
    "stateGroup",
    "parseTime",
    "relativeTime",
    "buildRoster",
    "layoutTimeline",
    "OfficeShell",
    "AgentRoster",
    "AgentPanel",
    "TerminalView",
    "ChatPanel",
    "DiffView",
    "parseUnifiedDiff",
    "Timeline",
    "TimelinePanel",
    "SpecPanel",
    "formatSpecSummary",
    "lightTextLabel",
    "buildOrderTree",
    "isOverdue",
    "DEFAULT_ORDER_SETTINGS",
    "detectAlerts",
    "worstLight",
    "alertText",
    "DEFAULT_ALERT_SETTINGS",
    "OrderTree",
    "AlertsPanel",
    "AlertBadge",
    "FirstRunWizard",
    "DisconnectDialog",
  ] as const;

  it("exports every public name for C-92 through C-100, C-116 and C-122", () => {
    for (const name of required) {
      expect(office).toHaveProperty(name);
    }
  });
});

describe(
  "c91_lint_rejects_raw_html",
  () => {
  let eslint: ESLint;

  beforeAll(() => {
    eslint = new ESLint({ overrideConfigFile: configPath });
  });

  async function lintSnippet(code: string, filePath: string) {
    const results = await eslint.lintText(code, { filePath });
    return results[0]?.messages.filter((m) => m.severity === 2) ?? [];
  }

  it("rejects dangerouslySetInnerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad() { return <div dangerouslySetInnerHTML={{ __html: "x" }} />; }`,
      "snippet.tsx",
    );
    expect(errors.some((e) => e.ruleId === "react/no-danger")).toBe(true);
  }, 30_000);

  it("rejects innerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad(el: HTMLElement) { el.innerHTML = "x"; }`,
      "snippet.ts",
    );
    expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
      true,
    );
  });

  it("rejects outerHTML", async () => {
    const errors = await lintSnippet(
      `export function Bad(el: HTMLElement) { return el.outerHTML; }`,
      "snippet.ts",
    );
    expect(errors.some((e) => e.ruleId === "no-restricted-properties")).toBe(
      true,
    );
  });
  },
  30_000,
);