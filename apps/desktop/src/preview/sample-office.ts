import type {
  OfficeAgentRef,
  OfficeEvent,
  OfficeMessage,
  SpecReportView,
} from "@colmena/office";

/** First roster agent; used when opening the office from the world tab. */
export const SAMPLE_FIRST_AGENT_ID = "alice";

const AGENTS: readonly OfficeAgentRef[] = [
  { id: "alice", kind: "claude_code", name: "Alice" },
  { id: "bob", kind: "cursor", name: "Bob" },
  { id: "grok", kind: "grok_build", name: "Grok Build" },
  { id: "open", kind: "opencode", name: "OpenCode" },
  { id: "copilot", kind: "copilot", name: "Copilot" },
  { id: "anti", kind: "antigravity", name: "Antigravity" },
];

const NAME_BY_ID = new Map(AGENTS.map((agent) => [agent.id, agent.name]));

export function sampleAgentName(id: string): string {
  return NAME_BY_ID.get(id) ?? id;
}

function isoAt(now: number, offsetMs: number): string {
  return new Date(now - offsetMs).toISOString();
}

export function buildSampleEvents(now: number): OfficeEvent[] {
  const events: OfficeEvent[] = [];
  const kinds: OfficeEvent["kind"][] = [
    "tool_started",
    "tool_finished",
    "note",
    "message",
    "tool_started",
    "tool_finished",
  ];
  const activities: OfficeEvent["activity"][] = [
    "editing",
    "running",
    "reading",
    "planning",
    "delegating",
    "idle",
  ];

  for (let i = 0; i < 40; i++) {
    const agent = AGENTS[i % AGENTS.length]!;
    const progress = i / 39;
    const offsetMs = Math.round((1 - progress) * 20 * 60_000);
    const activity = activities[i % activities.length]!;
    events.push({
      id: `evt-${i}`,
      time: isoAt(now, offsetMs),
      agent,
      kind: kinds[i % kinds.length]!,
      activity,
      text: `Sample event ${i + 1} for ${agent.name}`,
      task: i % 3 === 0 ? `preview-task-${(i % 4) + 1}` : undefined,
      tool: i % 2 === 0 ? "Read" : undefined,
    });
  }

  for (const target of [
    { id: "bob", activity: "waiting_permission" as const },
    { id: "grok", activity: "failed" as const },
  ]) {
    for (let i = events.length - 1; i >= 0; i--) {
      if (events[i]!.agent.id === target.id) {
        events[i] = { ...events[i]!, activity: target.activity };
        break;
      }
    }
  }

  return events;
}

export function buildSampleMessages(now: number): OfficeMessage[] {
  return [
    {
      id: "order-answered",
      time: isoAt(now, 12 * 60_000),
      from: "alice",
      to: "bob",
      kind: "order",
      text: "Ship the preview office tab.",
      task: "015-T1",
      criteria: ["C-171"],
    },
    {
      id: "delivery-answered",
      time: isoAt(now, 11 * 60_000),
      from: "bob",
      to: "alice",
      kind: "delivery",
      text: "Office tab renders with sample data.",
      reply_to: "order-answered",
      criteria: [],
    },
    {
      id: "order-unanswered",
      time: isoAt(now, 40 * 60_000),
      from: "bob",
      to: "alice",
      kind: "order",
      text: "Review the order tree layout.",
      task: "015-T1",
      criteria: ["C-170"],
    },
    {
      id: "order-second",
      time: isoAt(now, 6 * 60_000),
      from: "open",
      to: "grok",
      kind: "order",
      text: "Polish the world envelopes.",
      task: "012-T2",
      criteria: [],
    },
    {
      id: "question-1",
      time: isoAt(now, 9 * 60_000),
      from: "copilot",
      to: "anti",
      kind: "question",
      text: "Which tab should we open first?",
      criteria: [],
    },
    {
      id: "answer-1",
      time: isoAt(now, 8 * 60_000),
      from: "anti",
      to: "copilot",
      kind: "delivery",
      text: "Start on the Office tab.",
      reply_to: "question-1",
      criteria: [],
    },
    {
      id: "notice-1",
      time: isoAt(now, 4 * 60_000),
      from: "alice",
      to: "bob",
      kind: "notice",
      text: "Preview mode uses sample data only.",
      criteria: [],
    },
    {
      id: "notice-2",
      time: isoAt(now, 3 * 60_000),
      from: "grok",
      to: "open",
      kind: "notice",
      text: "Nothing here talks to the core yet.",
      criteria: [],
    },
  ];
}

export const SAMPLE_SPEC_REPORT: SpecReportView = {
  root: "/workspace/colmena",
  features: [
    {
      id: "015",
      slug: "preview",
      title: "Preview with sample data",
      criteria: [
        {
          id: "C-170",
          title: "Opening the preview",
          task: "T1",
          manual_reason: null,
          light: "yellow",
          tests: [
            {
              name: "c170_preview_button_opens_preview",
              file: "apps/desktop/src/preview/c170.test.tsx",
              line: 1,
              ignored: false,
              outcome: "passed",
            },
          ],
        },
        {
          id: "C-171",
          title: "The office tab",
          task: "T1",
          manual_reason: null,
          light: "green",
          tests: [],
        },
      ],
    },
  ],
  problems: 0,
  unknown: 0,
  skipped: 0,
  results_files: 0,
  summary: {
    green: 1,
    red: 0,
    yellow: 1,
    grey: 0,
    manual: 0,
  },
};

export const SAMPLE_DIFF_TEXT = `diff --git a/ui/office/src/components/ChatPanel.tsx b/ui/office/src/components/ChatPanel.tsx
--- a/ui/office/src/components/ChatPanel.tsx
+++ b/ui/office/src/components/ChatPanel.tsx
@@ -1,4 +1,5 @@
 import { useState } from "react";
+// preview sample diff
 import "./ChatPanel.css";

diff --git a/apps/desktop/src/preview/README.md b/apps/desktop/src/preview/README.md
--- a/apps/desktop/src/preview/README.md
+++ b/apps/desktop/src/preview/README.md
@@ -1,2 +1,3 @@
 # Preview
 Temporary showcase for merged UI packages.
+Delete this folder when live wiring lands.
`;

export const SAMPLE_DIFF_FILES = [
  { path: "ui/office/src/components/ChatPanel.tsx", added: 1, removed: 0, binary: false },
  { path: "apps/desktop/src/preview/README.md", added: 1, removed: 0, binary: false },
] as const;

export const SAMPLE_UNTRACKED = ["scratch/ideas.txt"] as const;