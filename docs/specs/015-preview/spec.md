# Feature 015: Preview with sample data

- **Status:** T1 can start now. Features 009 T1 to T4, 010 T1 and T2, 011 T6, 012 T1 to T4, 013 T1 and 014 T4 (the presentational parts) are merged.
- **Stories:** none of their own. This lets David and early users see the merged UI parts in the real app before the core and contracts land (feature 002, PR #22).
- **Decisions:** none.

## Summary

The app on `master` still only shows `Colmena v<version>`. The office (009, 010, 011), the 3D world (012), the first-run assistant (013) and the terminal, chat and diff views (014) are merged as presentational packages, but they are not wired to the app, because the wiring tasks need the contracts.

This feature adds a **preview mode**. The app shows those parts with made-up sample data and no core at all. It is a temporary, read-only showcase. The wiring tasks (009 T5, 012 T5 and later) replace it with live data and then delete it.

The rules that matter most:
- **Sample data only.** The preview never calls a Tauri command other than the existing `app_info`. Nothing under `src/preview/` imports `@colmena/contracts`.
- **Easy to delete.** Everything lives in one folder, `apps/desktop/src/preview/`, plus one switch in `App.tsx`.

## Acceptance criteria

- **C-170: Opening the preview.**
  - The app shows the preview when it starts with `?preview` in its URL, or when the user presses a `Preview` button that the home screen gains under `Colmena v<version>`. The button text is `Preview the office and the 3D world (sample data)`.
  - The preview has a header with the text `Preview with sample data. Nothing here is real yet.` and a `Back` button that returns to the home screen.
  - Two tabs follow the WAI-ARIA tabs pattern: `Office` and `3D world`.
  - Tests, in `apps/desktop/src/preview/*.test.tsx` with the existing `App.test.tsx` setup, and with `WorldView` mocked because jsdom has no WebGL: `c170_preview_button_opens_preview`, `c170_query_opens_preview`, `c170_back_returns_home`, `c170_tabs` (`role` `tablist`, `tab` and `tabpanel`, `aria-selected` follows the active tab, and the arrow keys move between tabs).

- **C-171: The office tab.** It renders `OfficeShell` from `@colmena/office` with sample data from one module, `apps/desktop/src/preview/sample-office.ts`, that builds:
  - 6 agents of different kinds and activities, one of them waiting for permission and one failed;
  - 40 events over the last 20 minutes, spread over those agents, so the roster and the timeline are full;
  - 8 messages: two orders, a question and its answer, one delivery that replies to an order, and one order old enough to show the "unanswered order" alert.

  - **The unanswered order** is at least 35 minutes old and has no reply, because the default overdue time is 30 minutes.
  - **`OfficeShell` slots:**
    - `tasks`: `AgentRoster` (with `agents` from `buildRoster(events, now)`, `selectedId`, `onSelect` and `now`) above `TimelinePanel` (with `agents`, `events`, `messages` and `onSelectAgent`);
    - `agent`: `AgentPanel` for the selected agent (with `agent`, `events`, a `chat` slot and a `diff` slot, and no `terminal` slot). The `chat` slot is `ChatPanel` with two fixed sample turns, `busy` false, no-op `onSend` and `onCancel`, and `disabledReason` `Chat is not connected in the preview.`. The `diff` slot is `DiffView` with a fixed sample diff of two files, `untracked` with one path, `truncated` false and a no-op `onRefresh`;
    - `communications`: `OrderTree` (with `roots` from `buildOrderTree(messages, now).roots`, `agentName` and `onSelectMessage`) above `AlertsPanel` (with `alerts` from `detectAlerts({ tree, now, settings: DEFAULT_ALERT_SETTINGS })`, `agentName`, `onSelectAgent`, `onSelectMessage`, and an `onDismiss` that hides the alert for the session);
    - `spec`: `SpecPanel` with a fixed sample report, `loading` false, a fixed `root`, and no-op `onRootChange`, `onLoad` and `onRefresh`.
  - Selecting an agent anywhere (roster, timeline, alerts) selects it in `AgentPanel`.
  - Times are computed from `Date.now()` when the tab opens, so the sample always looks recent.
  - Tests: `c171_office_renders_sample` (the roster shows 6 agents, the timeline has rows, the order tree shows the delivery under its order, and the alerts panel shows the unanswered-order alert), `c171_select_agent_opens_panel`.

- **C-172: The 3D world tab.** It renders `WorldView` from `@colmena/world` with the agents and messages that `makeSampleWorld(12, Date.now())` returns, so the envelopes always point at agents in the world. `WorldView` gets `projectName` `Sample project`, `agents`, `messages`, `onSelect`, and `onOpenInOffice`, which switches to the Office tab and selects the first office sample agent. (The world and office samples have different agents, which is fine for a showcase.)
  - It follows every rule of feature 012, including the WebGL fallback and reduced motion.
  - The tab is loaded with `React.lazy`, so the home screen does not load three.js.
  - **CSP:** the tab must render in the built app under the current CSP in `tauri.conf.json`, with no CSP errors in the console. If it needs a CSP change, the PR stops and asks the orchestrator, because C-173 allows no change there.
  - Tests: `c172_world_tab_lazy` (with `WorldView` mocked, it appears only after the tab is chosen), `c172_open_in_office_switches_tab`.

- **C-173: Easy removal.** All preview code is under `apps/desktop/src/preview/`. Outside that folder, the only changes are the switch and the button in `App.tsx`, the dependencies in `apps/desktop/package.json`, and the lockfile. The dependencies are `@colmena/office` and `@colmena/world` as `workspace:*`, plus the peers of `@colmena/world`: `three` ^0.171.0, `@react-three/fiber` ^9.1.1 and `@react-three/drei` ^10.0.0, and the devDependency `@types/three` ^0.171.0.
  - A short `apps/desktop/src/preview/README.md` says that the preview is temporary, and that it is removed by deleting the folder and the switch.
  - No new Tauri command, capability or permission. The C-08 test does not change.
  - Test: the existing `c08_capabilities_minimal` still passes unchanged.

## Out of scope

| Item | Where it goes |
| --- | --- |
| Live data from the core | 009 T5, 010 T3, 011 T7, 012 T5 and later tasks |
| The first-run assistant in the preview | 013 T3, which needs the settings file |
| A terminal in the preview | 014 T5a, which needs the PTY in the core |
