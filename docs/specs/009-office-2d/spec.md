# Feature 009: 2D office: agents, timeline, agent panel

- **Status:**
  - T1 can start now: it needs nothing that is not on `master`.
  - T2, T3 and T4 need T1.
  - T5 also needs feature 002 (contracts v1, #22) and feature 003 T2 (`@colmena/shared`).
  - T6 needs T5.
- **Stories:** US-04 (partly, see "Out of scope"), US-06 (the timeline half).
- **Decisions:** none new. This spec moves the in-app terminal out of 009 into a new feature 014, and amends the sentence in feature 007 that said 009 would replace the Claude Code console window.

## Summary

The 2D office is the view where the user works. It has four panels, as in `docs/vision.md`:

1. **Tasks:** the board of tasks. Feature 007 T3 builds its first version, the tasks panel.
2. **Agent:** one agent in detail.
3. **Communications:** the order tree and the message list. Feature 010 fills it in.
4. **Spec:** the acceptance criteria and their traffic light. Feature 011 T6 and T7 fill it in.

This feature delivers:
- the office shell with its four panels;
- the **agent roster**: every agent Colmena has seen, with what it is doing now;
- the **timeline**: one row per agent, its actions over time, and the messages between agents as arrows from row to row;
- the **agent panel**: one agent's header, its activity history and a slot for the terminal of feature 014;
- the wiring of all this to the event bus in the desktop app.

The components live in a new pnpm package, `@colmena/office`, in `ui/office/`. They are **presentational**: they take plain data as props and never talk to Tauri. They use their own view-model types, which have the same field names as the contracts, so a contract `Event` can be passed in as it is. Only the wiring task (T5) imports the contracts.

This split lets the components be built before the contracts are merged, and keeps the UI free of wire details.

## Trust model

- **Event and message text** comes from agents, through the adapters. It is untrusted. The adapters already cap its length and remove control characters (features 002, 005 and 006), but the UI still treats every string as plain text:
  - it never uses `dangerouslySetInnerHTML`, `innerHTML` or `outerHTML`, and the package's lint config rejects them (C-91);
  - it never turns text into links or markup;
  - long text is cut with CSS, and the full text goes only in a `title` attribute.
- **Volume:** a noisy agent must not freeze the UI. The pure functions cap what they keep (C-93, C-94), and the components draw only what those functions return.

## View model

The package defines these types in `ui/office/src/model/`, with no React import, so they can move later if another package needs them. They are a subset of contracts v1 (`contracts/generated/ts/` on #22): the same field names and the same value lists, keeping only what the office reads. Fields the office does not read are left out, so a later contract change breaks less.

```ts
export type OfficeActivity =
  | "editing" | "running" | "reading" | "planning" | "delegating"
  | "waiting_permission" | "failed" | "idle";

export type OfficeAgentKind =
  | "claude_code" | "cursor" | "grok_build" | "opencode" | "copilot"
  | "antigravity" | "gemini" | "codex" | "other";

export type OfficeEventKind =
  | "session_started" | "session_ended" | "tool_started" | "tool_finished"
  | "permission_requested" | "permission_resolved" | "subagent_started"
  | "subagent_finished" | "message" | "error" | "note" | "unknown";

export type OfficeMessageKind = "order" | "question" | "delivery" | "notice";

export type OfficeAgentRef = { id: string; kind: OfficeAgentKind; name: string };

export type OfficeEvent = {
  id: string;
  time: string;            // RFC 3339, UTC
  agent: OfficeAgentRef;
  parent_agent?: string;
  kind: OfficeEventKind;
  tool?: string;
  activity: OfficeActivity;
  text: string;
  task?: string;
  branch?: string;
};

// Amended by feature 010 (C-119): OfficeMessage also has `criteria: string[]`.
export type OfficeMessage = {
  id: string;
  time: string;            // RFC 3339, UTC
  from: string;
  to: string;
  kind: OfficeMessageKind;
  text: string;
  task?: string;
  reply_to?: string;
};
```

Each activity belongs to one **state group**, which sets the roster order and the colour family:

| Activity | State group | Label shown |
| --- | --- | --- |
| `waiting_permission` | `waiting` | Waiting for permission |
| `failed` | `failed` | Failed |
| `editing` | `active` | Editing |
| `running` | `active` | Running a command |
| `reading` | `active` | Reading |
| `planning` | `active` | Planning |
| `delegating` | `active` | Handing out work |
| `idle` | `idle` | Free |

Agent kind labels: `claude_code` "Claude Code", `cursor` "Cursor", `grok_build` "Grok Build", `opencode` "OpenCode", `copilot` "Copilot", `antigravity` "Antigravity", `gemini` "Gemini", `codex` "Codex", `other` "Other agent".

## Acceptance criteria

Criterion ids continue from feature 007. Every criterion needs a test whose name or doc comment contains its id. Component tests use Vitest and Testing Library, as `apps/desktop` does, plus `@testing-library/user-event` for every keyboard test (`fireEvent` does not turn Enter or Space into a native button click in jsdom). Local `HH:MM` and `HH:MM:SS` texts depend on the machine's time zone: `vitest.config.ts` sets `process.env.TZ = "UTC"` before the tests run, so CI and local runs agree.

### Package and pure functions (T1)

- **C-91: The package.** `ui/office/` is the pnpm package `@colmena/office`.
  - It is `private`, `"type": "module"`, and has its own `package.json`, `tsconfig.json`, Vitest config and ESLint config. No root file changes: `pnpm-workspace.yaml` already includes `ui/*`, and the root `lint` and `test` scripts run every package's own scripts.
  - Its scripts follow `apps/desktop`: `lint` runs ESLint and `tsc --noEmit`, and `test` runs `vitest run`.
  - `react` and `react-dom` 19 are peer dependencies, and dev dependencies for the tests. Dev tooling uses the same major versions as `apps/desktop` at the time of the PR.
  - It does not depend on `@tauri-apps/*`, on the contracts, or on `@colmena/shared`.
  - Everything public is exported from `src/index.ts`.
  - **Lockfile:** the PR commits the regenerated `pnpm-lock.yaml`, because CI runs `pnpm install --frozen-lockfile`, and lists each new dependency and why. `eslint-plugin-react` is new to the repository; it is needed for `react/no-danger`.
  - **Plain text only:** the ESLint config enables `react/no-danger` (from `eslint-plugin-react`), and uses `no-restricted-properties` to reject `innerHTML` and `outerHTML`.
  - Tests:
    - `c91_package_exports` imports `src/index.ts` and checks that every public name of C-92 to C-94 is exported. T2, T3 and T4 add their own names to this test;
    - `c91_lint_rejects_raw_html` runs ESLint's Node API with the package config on three small source strings, using `dangerouslySetInnerHTML`, `innerHTML` and `outerHTML`, and checks that each one gives an error.

- **C-92: The view model.** `src/model/` holds the types above, plus:
  - runtime lists `ACTIVITIES`, `AGENT_KINDS`, `EVENT_KINDS` and `MESSAGE_KINDS`, each typed as a readonly array of its union, in the order shown above;
  - `stateGroup(activity)`, `activityLabel(activity)` and `agentKindLabel(kind)`, which follow the tables above. The contracts say that agent kinds and event kinds are open, so a value outside the lists can arrive at run time. For such a value, `stateGroup` returns `idle`, `activityLabel` returns the raw string, and `agentKindLabel` returns "Other agent". None of them throws;
  - `parseTime(time): number | undefined`. It first checks the string against the RFC 3339 date-time pattern `^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,9})?(Z|[+-]\d{2}:\d{2})$`, then uses `Date.parse`. It returns epoch milliseconds, or `undefined` when the pattern does not match or `Date.parse` gives `NaN`;
  - `relativeTime(then, now)`, the text used by C-96: with `d = floor((now - then) / 1000)` seconds, "just now" when `d < 10`, "`d`s ago" when `d < 60`, "`floor(d / 60)`m ago" when `d < 3600`, "`floor(d / 3600)`h ago" when `d < 86400`, and "`floor(d / 86400)`d ago" after that. A time in the future reads "just now".
  - The model folder never imports React.
  - Tests:
    - `c92_lists_match_spec` compares each list with the values written in this spec. The check against the contracts themselves is C-101;
    - `c92_labels_and_groups` checks every row of both tables, and the fallbacks for an unknown activity and an unknown kind;
    - `c92_parse_time` checks `2026-12-22T10:00:00Z`, `2026-12-22T10:00:00.123+01:00`, an empty string, `2026-12-22` (a date only, rejected) and `yesterday`;
    - `c92_relative_time` checks each boundary: 9 s, 10 s, 59 s, 60 s, 3599 s, 3600 s, 86399 s, 86400 s, and a future time.

- **C-93: The roster.** `buildRoster(events, now)` is a pure function. `events` is a readonly array of `OfficeEvent`, `now` is epoch milliseconds. It returns `{ agents: RosterAgent[], dropped: number }`.
  - `RosterAgent` is `{ id, kind, name, activity, group, lastText, lastTime, task?, branch?, parentId?, eventCount, stale }`.
  - **Latest event:** for each agent id, the event with the greatest `parseTime(time)` wins. On a tie, the one later in the array wins. `kind`, `name`, `activity`, `lastText`, `task`, `branch` and `parentId` come from that event. `eventCount` counts all of that agent's valid events.
  - **Bad times:** an event whose time does not parse is ignored and not counted.
  - **Stale:** `stale` is true when `now - lastTime` is more than 5 minutes (300,000 ms) and the group is `active`. A stale agent keeps its activity: the UI only shows that it has gone quiet.
  - **Order:** by group, `waiting`, then `failed`, then `active`, then `idle`. Inside a group, by `name`, then by `id`, using `localeCompare` with no locale argument.
  - **Cap:** at most 200 agents. When there are more, the agents with the oldest `lastTime` are dropped first, ties broken by dropping the greater `id` first, and `dropped` says how many. The cap is applied before sorting, so the agents kept are still in the group order. `eventCount` of a kept agent counts all of its valid events.
  - Tests: `c93_latest_event_wins`, `c93_tie_takes_later_in_array`, `c93_bad_time_ignored`, `c93_stale_only_when_active`, `c93_group_order`, `c93_cap_200_drops_oldest`.

- **C-94: The timeline layout.** `layoutTimeline(input)` is a pure function. `input` is `{ agents: readonly RosterAgent[], events, messages, start, end, width, rowHeight }`, where `start` and `end` are epoch milliseconds, and `end` is greater than `start`.
  - It returns `TimelineLayout`:

    ```ts
    type TimelineMark = {
      eventId: string; agentId: string; x: number; time: number;  // epoch ms
      activity: string; kind: string; tool?: string; text: string;
    };
    type TimelineArrow = {
      messageId: string; fromId: string; toId: string; kind: string;
      x: number; time: number; y1: number; y2: number; text: string;
    };
    type TimelineRow = { agentId: string; name: string; y: number; marks: TimelineMark[] };
    type TimelineLayout = {
      rows: TimelineRow[]; arrows: TimelineArrow[];
      droppedMarks: number; droppedArrows: number;
    };
    ```
  - **Rows:** one per agent, in the order given. Row `i` has `y = i * rowHeight + rowHeight / 2`.
  - **Time to x:** for a time `t` in epoch milliseconds, `x = (t - start) / (end - start) * width`. Marks and arrows use the same formula. The window is closed: `t == start` and `t == end` are inside.
  - **Marks:** each event of an agent that has a row, whose time parses and falls in the window, becomes a mark. Marks in a row are sorted by time, oldest first.
  - **Arrows:** each message whose time parses and falls in the window, and whose `from` and `to` both have rows, becomes an arrow at the message time, with `y1` the `from` row and `y2` the `to` row. A message whose `from` equals its `to` is left out. Arrows are sorted by time, oldest first.
  - **Left out silently:** events and messages outside the window, with a bad time, or naming an agent with no row. They are not counted anywhere.
  - **Caps:** at most 500 marks per row and 1,000 arrows. When a cap is hit, the oldest are dropped first. `droppedMarks` and `droppedArrows` count **only** the items dropped by a cap.
  - Tests: `c94_rows_follow_roster_order`, `c94_time_to_x`, `c94_outside_window_left_out`, `c94_arrows_between_rows`, `c94_self_message_left_out`, `c94_caps`.

### Shell and roster (T2)

- **C-95: The office shell.** `OfficeShell` takes `{ tasks, agent, communications, spec }`, each a `ReactNode`, or `undefined` for an empty panel.
  - It draws four regions, each a `<section>` with a heading and `aria-labelledby` pointing at it. The headings are "Tasks", "Agent", "Communications" and "Spec".
  - Each region has `data-testid="office-panel-tasks"`, `office-panel-agent`, `office-panel-communications` or `office-panel-spec`.
  - An empty panel shows the text "Nothing here yet."
  - Layout: a CSS grid. Below 900 px of width the regions stack in the order above. There is no test for the layout itself.
  - Tests: `c95_four_panels`, `c95_empty_panel_placeholder`.

- **C-96: The agent roster.** `AgentRoster` takes `{ agents: RosterAgent[], selectedId?: string, onSelect(id: string), now: number }`.
  - A list, `data-testid="agent-roster"`. Each agent is a `<button>` inside a list item, `data-testid="roster-agent"`, with `data-agent-id`, `data-activity` and `data-stale` (`"true"` or `"false"`).
  - Each item shows: the name, the kind label, the activity label, `lastText` and how long ago `lastTime` was, from `relativeTime(lastTime, now)` (C-92).
  - Each activity also has an icon or colour mark. The mark is decorative (`aria-hidden="true"`); the activity label is always shown as text, so state is never told by colour alone.
  - A stale agent shows "quiet for Nm" next to the activity label.
  - The selected item has `aria-pressed="true"`; the others have `"false"`. Clicking an item, or pressing Enter or Space on it, calls `onSelect` with its id.
  - With no agents, the roster shows "No agents yet. Start a task or turn on demo mode."
  - **Plain text:** test `c96_text_is_plain` renders an agent named `<script>alert(1)</script><b>x</b>` with the same `lastText`, and checks that the page shows the literal text and has no `script` or `b` element.
  - Tests: `c96_renders_agents_in_order`, `c96_select_by_click_and_keyboard`, `c96_selected_is_pressed`, `c96_relative_time`, `c96_stale_note`, `c96_empty_state`.

### Timeline (T3)

- **C-97: The timeline.** `Timeline` takes `{ agents, events, messages, start, end, onSelectAgent(id) }`. It measures its own width (a `ResizeObserver`, with a fallback of 800 px when there is none, as in jsdom) and calls `layoutTimeline` with a row height of 28 px.
  - It draws an SVG, `data-testid="timeline"`, with:
    - one row label per agent, its name;
    - each mark as an SVG element, `data-testid="timeline-mark"`, with `data-activity`, `data-event-id` and `tabindex="0"`;
    - each arrow as a line with an arrowhead, `data-testid="timeline-arrow"`, with `data-kind` and `data-message-id`. Each message kind has its own colour **and** dash pattern: `order` solid, `question` dashed, `delivery` thick solid, `notice` dotted;
    - a time axis with at least 3 labelled ticks, in local `HH:MM` format.
  - **Text alternative:** next to the SVG, a visually hidden list, `data-testid="timeline-text"`, has one line per arrow: "HH:MM, <sender name> to <receiver name>, <kind>: <text>".
  - When marks or arrows were dropped, a note says "Some older items are not shown."
  - Tests: `c97_marks_and_arrows`, `c97_kinds_have_dash_patterns`, `c97_text_alternative`, `c97_dropped_note`.

- **C-98: Timeline controls.** `TimelinePanel` wraps `Timeline` and owns the window.
  - Window buttons "5 min", "15 min" and "1 h", with `aria-pressed` on the active one. The default is 15 min.
  - A "Live" toggle, on by default: while it is on, `end` follows the current time, updated every second, and `start = end - window`. Turning it off freezes the window.
  - **Tooltip:** it lives in `Timeline`. Hovering or focusing a mark shows one element, `data-testid="timeline-tooltip"`, with `role="tooltip"`, holding the mark's activity label, its tool when there is one, its local time `HH:MM:SS` and its text. Leaving or blurring the mark hides it.
  - Clicking a mark, or pressing Enter on it, calls `onSelectAgent` with the mark's `agentId`. `TimelinePanel` passes its own `onSelectAgent` prop through.
  - Tests, with fake timers: `c98_window_buttons`, `c98_live_follows_time`, `c98_pause_freezes`, `c98_tooltip_on_focus`, `c98_click_selects_agent`.

### Agent panel (T4)

- **C-99: The agent panel.** `AgentPanel` takes `{ agent?: RosterAgent, events: OfficeEvent[], terminal?: ReactNode, onOpenPermission?() }`. Feature 014 (C-146) adds the `chat` and `diff` slots.
  - With no agent, it shows "Choose an agent in the roster or the timeline."
  - **Header**, `data-testid="agent-header"`: the name, the kind label, the activity label, and the task and branch when present.
  - **Tabs:** "Activity", and "Terminal" only when `terminal` is given. They follow the WAI-ARIA tabs pattern: `role="tablist"`, `role="tab"` with `aria-selected`, and `role="tabpanel"`. Arrow keys move between tabs.
  - **Activity tab:** that agent's events, newest first, at most 200. Each row, `data-testid="activity-row"` with `data-kind`, shows the local time `HH:MM:SS`, a kind label, the tool when present, and the text.
  - **Filters:** buttons "All", "Tools" (`tool_started`, `tool_finished`), "Permissions" (`permission_requested`, `permission_resolved`) and "Errors" (`error`, plus any event whose activity is `failed`), with `aria-pressed`. The default is "All".
  - **Plain text:** test `c99_text_is_plain` does the same as `c96_text_is_plain` for an event text and a tool name.
  - Tests: `c99_no_agent`, `c99_header`, `c99_history_newest_first_capped`, `c99_filters`, `c99_terminal_tab_only_with_slot`, `c99_tabs_keyboard`.

- **C-100: Waiting for permission.** When the agent's activity is `waiting_permission`, the panel shows a banner, `data-testid="permission-banner"`, with `role="status"` and the text "This agent is waiting for your permission."
  - When `onOpenPermission` is given, the banner has a button "Answer", which calls it. Feature 006 T4 passes its permission dialog here. Without it, the banner has no button.
  - Tests: `c100_banner_when_waiting`, `c100_answer_button_only_with_callback`.

### Wiring in the app (T5)

- **C-101: The office in the app.** `apps/desktop` adds `@colmena/office` as a workspace dependency and makes the office its main view.
  - Events and messages come from `@colmena/shared` (`useBusItems`, C-30). The app passes contract `Event` and `Message` values to the office as they are, with no copying.
  - **Type check:** a type test, `c101_contract_types_assignable`, checks at compile time that `Event` is assignable to `OfficeEvent`, and `Message` to `OfficeMessage`. If a later contract change breaks this, the lint step fails.
  - `buildRoster` runs with `Date.now()`, recomputed when new items arrive and every 5 seconds.
  - The roster sits at the top of the Agent panel. Selecting an agent, in the roster or the timeline, shows it in `AgentPanel`. The selection is kept while that agent is still in the roster.
  - The timeline goes in the Communications panel until feature 010 adds the order tree next to it.
  - The Tasks panel holds feature 007 T3's tasks panel when it is merged, and is empty before that.
  - The Spec panel stays empty until feature 011 T7 wires it.
  - The C-31 demo toggle and debug list stay, below the office, with the same test ids, so C-32 keeps passing.
  - Tests in `apps/desktop`: `c101_contract_types_assignable`, `c101_selecting_agent_shows_panel` (with a mocked bus client), and the existing `c31_debug_list_renders_items`, still passing.

### End-to-end (T6)

- **C-102: The office with demo agents.** Test `c102_office_shows_demo_agents`: the app starts with `COLMENA_DEMO=1`. Within 5 seconds:
  - `agent-roster` has at least 2 `roster-agent` items with different `data-agent-id` values;
  - clicking the first one shows `agent-header` with that agent's name, and at least 1 `activity-row`;
  - `timeline` has at least 1 `timeline-mark`.

## Out of scope, and where it goes

| Item | Where it goes |
| --- | --- |
| The in-app terminal (ConPTY in the core, terminal panel), which replaces feature 007's Claude Code console window | Feature 014, "In-app terminal". It is part of the v1 gate, because the gate allows no external terminal. |
| The agent's chat: sending a prompt to an ACP agent and reading its answer | Feature 006 T4 builds the first version; it moves into the Agent panel in feature 014. |
| The diff of an agent's worktree | Feature 014. |
| The order tree, and alerts | Feature 010. |
| The spec panel | Feature 011 T6 and T7. |
| Storing events across restarts | A later feature; the office shows only what the bus holds (C-30 keeps the last 1,000 items). |
| Agent avatars and themes | Not planned. |
