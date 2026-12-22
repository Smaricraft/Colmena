# Feature 010: Communications panel and alerts

- **Status:**
  - T1 can start now: feature 009 T1 (`@colmena/office`) is merged.
  - T2 needs T1.
  - T3 needs T2, feature 009 T5 (the office in the app) and feature 011 T7 (the spec report in the app).
  - T4 needs T3.
- **Stories:** US-06 (the order tree half; the timeline is feature 009), US-07 (partly: see "Out of scope"), US-08.
- **Decisions:** none new. It follows the pattern of feature 009: presentational components and pure functions in `@colmena/office`, wired by the app. It amends feature 009's `OfficeMessage` to carry `criteria`.

## Summary

Seeing messages is not enough: the value is Colmena warning the user when coordination goes wrong (`docs/vision.md`, "The alerts that make it useful"). This feature adds:

- the **order tree**: every order, with the questions, answers and deliveries that hang from it, and the state of each order;
- three **alerts**:
  - **unanswered order:** an order has waited too long for a delivery;
  - **loop:** two agents keep passing the same task back and forth;
  - **delivery without proof:** an agent delivered work whose criteria are not green in the last spec report;
- an **alert list** in which each alert points at the agent and the task involved, so the user can act in one click.

Everything is computed in the UI from the bus messages (feature 003) and the last spec report (feature 011), by pure functions. Nothing is stored: after a restart, alerts are worked out again from what the bus holds.

## Trust model

As in feature 009: message text comes from agents and is untrusted, shown as plain text only, under the package's lint rules (C-91). `reply_to` links come from agents too, so the tree guards against self-replies, cycles and deep chains (C-120). Every list is capped.

## Rules shared by the tree and the alerts

- **Criterion ids are unique in a repository.** That is a rule of Colmena's specs (`docs/specs/README.md`). If a spec report holds the same id twice, the worst light wins, in the order `red`, `grey`, `yellow`, `green`, `manual`.
- **Overdue:** an order is overdue when it has no delivery and `now - time > settings.overdueMinutes` minutes (default 30). The tree's `overdue` state and the "unanswered order" alert both use one function, `isOverdue(node, now, settings)`, so they can never disagree.
- **Time:** every function takes `now` as epoch milliseconds. A message whose time does not parse (feature 009's `parseTime`) is ignored everywhere and not counted.

## Acceptance criteria

Criterion ids continue from feature 011 (C-118). Every criterion needs a test whose name or doc comment contains its id. The test rules of feature 009 apply: Vitest, Testing Library, `@testing-library/user-event` for keyboard tests, `TZ=UTC`.

### Model, tree and alerts (T1)

- **C-119: Messages carry criteria.** Feature 009's `OfficeMessage` gains `criteria: string[]`, as in the contracts, where the field is required (an empty array when absent). The C-101 type check still holds. `c92_*` and `c94_*` keep passing; tests that build messages add `criteria: []`.
  - Test `c119_message_has_criteria` (a type-level check with `expectTypeOf`, plus one runtime fixture).

- **C-120: The order tree.** `buildOrderTree(messages, now, settings?)` is a pure function in `ui/office/src/model/orders.ts`. It returns `{ roots: OrderNode[], dropped: number }`:

  ```ts
  type OrderState = "open" | "answered" | "delivered" | "overdue";
  type OrderNode = {
    message: OfficeMessage;
    time: number;                 // epoch ms
    state: OrderState | null;     // set for orders and questions; null for the rest
    children: OrderNode[];
  };
  type OrderSettings = { overdueMinutes: number };   // default { overdueMinutes: 30 }
  ```

  - **Links:** a message whose `reply_to` names another message in the input becomes a child of that message. Any other message is a root: no `reply_to`, a `reply_to` naming an unknown id, a self-reply (`reply_to === id`), or a message that would close a cycle.
  - **Cycles:** links are followed from each message towards its ancestors. If a message is met twice, the link that closes the cycle is cut, and that message becomes a root. No message is lost, and none appears twice.
  - **Depth:** at most 16 levels. A message deeper than that becomes a root.
  - **Duplicates:** if two messages share an id, the first one in the input is kept, and the other counts in `dropped`.
  - **Order:** roots and children are sorted by time, oldest first, then by id.
  - **State of an order:** `delivered` when any descendant is a `delivery`; otherwise `overdue` when `isOverdue` holds; otherwise `open`.
  - **State of a question:** `answered` when it has at least one child; otherwise `open`. Questions are never overdue.
  - **Caps:** at most 2,000 messages are read (the most recent ones); older ones count in `dropped`.
  - `isOverdue(node, now, settings)` is exported from the same file.
  - Tests: `c120_links_and_roots`, `c120_unknown_reply_is_root`, `c120_self_reply_is_root`, `c120_cycle_is_cut`, `c120_depth_cap_16`, `c120_duplicate_ids`, `c120_order_states`, `c120_question_states`, `c120_sorting`, `c120_cap_2000`.

- **C-121: Alerts.** `detectAlerts(input)` is a pure function in `ui/office/src/model/alerts.ts`.
  - Input: `{ messages, tree: OrderNode[], lights?: { takenAt: number, byCriterion: Record<string, SpecLight> }, now, settings }`. `SpecLight` comes from feature 011's `src/model/spec.ts` (C-116). If that file is not merged yet, T1 defines the same union in `alerts.ts` and T6 of feature 011 replaces it with an import.
  - `settings` is `{ overdueMinutes: number, loopCount: number, loopWindowMinutes: number }`, default `{ 30, 4, 30 }`.
  - Output: `Alert[]`, sorted by `time`, newest first, then by `id`:

    ```ts
    type Alert = {
      id: string;                   // stable while the cause lasts
      kind: "unanswered_order" | "loop" | "delivery_without_proof";
      time: number;                 // when the alert started, epoch ms
      agents: string[];             // agent ids involved, sorted
      task?: string;
      messageId: string;            // the message to jump to
      text: string;                 // fixed wording below
    };
    ```
  - **Unanswered order:** one alert per order node for which `isOverdue` holds. `id` is `unanswered:<order id>`, `time` is the order's time plus the threshold, `agents` are its `to` and `from`, `messageId` is the order's id. Text: "<to> has not delivered the order from <from> for <N> minutes." where `N` is `floor((now - order time) / 60000)`.
  - **Loop:** for each task (messages with no `task` never make a loop), and each pair of agents, look at the `order` messages between those two agents on that task within the last `loopWindowMinutes`, oldest first. When at least `loopCount` of them alternate direction (A to B, B to A, A to B, …, each one in the opposite direction from the previous), there is one alert. `id` is `loop:<first agent>|<second agent>:<task>:<id of the first order of the run>`, with the two agent ids sorted, so it stays the same while the loop grows. `time` is the time of the order that reached `loopCount`. Text: "<a> and <b> have passed task <task> back and forth <count> times."
  - **Delivery without proof:**
    - Only when `lights` is given.
    - For each `delivery` message: the criteria to check are the union of the delivery's own `criteria` and those of the order it replies to (its nearest `order` ancestor in the tree). When that union is empty, there is no alert.
    - A delivery newer than `lights.takenAt` is not judged yet: no alert, and the tree shows it as "pending check" (C-123).
    - Otherwise there is an alert when any of those criteria has a light other than `green` or `manual`, or is missing from `byCriterion`. `id` is `proof:<delivery id>`, `time` is the delivery's time, `agents` are its `from` and `to`, `messageId` is the delivery's id. Text: "<from> delivered without proof: <ids> not green as of the report at HH:MM." with the failing ids sorted and joined by ", ", at most 10 then "and N more".
  - Names in the texts are agent ids; the app may swap them for display names (C-124).
  - **Cap:** at most 200 alerts, newest kept.
  - Tests: `c121_unanswered_after_threshold`, `c121_unanswered_matches_tree_state`, `c121_loop_alternating_orders`, `c121_no_loop_without_task`, `c121_loop_id_stable_as_it_grows`, `c121_proof_union_of_order_and_delivery`, `c121_proof_empty_criteria_no_alert`, `c121_proof_pending_when_newer_than_report`, `c121_proof_missing_criterion_alerts`, `c121_proof_green_and_manual_pass`, `c121_duplicate_ids_worst_light`, `c121_sorting_and_cap`.

### Components (T2)

- **C-122: Exports.** T2 adds `OrderTree`, `AlertsPanel` and `AlertBadge` to `src/index.ts` and to `c91_package_exports`. T1 adds `buildOrderTree`, `isOverdue`, `detectAlerts` and the types.

- **C-123: `OrderTree`.** Props: `{ roots: OrderNode[], agentName(id: string): string, lightsTakenAt?: number, onSelectMessage(message: OfficeMessage), selectedMessageId?: string }`.
  - A tree, `data-testid="order-tree"`, with `role="tree"`. Each node is `role="treeitem"`, `data-testid="order-node"`, with `data-message-id`, `data-kind` and `data-state` (the state, or `none`). Nodes with children have `aria-expanded` and start expanded.
  - Each node shows: the local time `HH:MM`, "<from name> → <to name>", the kind as text ("Order", "Question", "Delivery", "Notice"), the state as text when set ("Open", "Answered", "Delivered", "Overdue"), and the text.
  - A delivery newer than `lightsTakenAt` shows "Pending check".
  - Keyboard: Up and Down move between visible nodes, Right expands or moves to the first child, Left collapses or moves to the parent, Enter selects (calls `onSelectMessage`). One node is in the tab order at a time (roving `tabindex`).
  - With no messages: "No messages yet. Orders, questions and deliveries between agents appear here."
  - Tests: `c123_renders_nested_nodes`, `c123_states_as_text`, `c123_pending_check`, `c123_keyboard_navigation`, `c123_select_calls_back`, `c123_empty_state`, `c123_text_is_plain`.

- **C-124: `AlertsPanel` and `AlertBadge`.**
  - `AlertsPanel` props: `{ alerts: Alert[], agentName(id: string): string, onSelectAgent(id: string), onSelectMessage(id: string), onDismiss(alertId: string), proofDisabledReason?: string }`.
    - A list, `data-testid="alerts-panel"`. Each alert, `data-testid="alert"` with `data-alert-id` and `data-kind`, shows a kind label ("Unanswered order", "Loop", "Delivery without proof"), the local time `HH:MM`, and the text with agent ids replaced by `agentName(id)`.
    - Buttons on each alert: one "Go to <name>" per agent (calls `onSelectAgent`), "Show message" (calls `onSelectMessage`), and "Dismiss" (calls `onDismiss`).
    - When `proofDisabledReason` is set, a note at the top shows it.
    - With no alerts: "No alerts. Colmena warns you here when an order waits too long, two agents loop, or work is delivered without proof."
  - `AlertBadge` props: `{ count: number, onClick() }`. A button, `data-testid="alert-badge"`, with the text "Alerts" and the count, and `aria-label="<count> alerts"`. With 0 it still shows, without the count.
  - Tests: `c124_alert_rows`, `c124_names_replace_ids`, `c124_buttons_call_back`, `c124_proof_disabled_note`, `c124_empty_state`, `c124_badge`, `c124_text_is_plain`.

### Wiring in the app (T3)

- **C-125: Communications and alerts in the app.**
  - The Communications panel (feature 009) gets two tabs, "Orders" and "Timeline", following the WAI-ARIA tabs pattern. "Orders" shows `OrderTree`; "Timeline" shows 009's `TimelinePanel`. The default is "Orders".
  - The app header gets `AlertBadge`. Clicking it shows `AlertsPanel` in the Communications panel, as a third tab, "Alerts".
  - **Data:** messages come from the bus. The tree and the alerts are recomputed when messages arrive and **every 30 seconds**, so overdue orders appear even when nothing new arrives.
  - **Lights:** from the last spec report the Spec panel loaded (feature 011 T7), with `takenAt` the time it arrived. Without a report, delivery-without-proof is off, and `proofDisabledReason` is "Load a spec report in the Spec panel to check deliveries."
  - **Names:** `agentName(id)` uses 009's roster name when the agent is known, else the id.
  - **Dismissing:** dismissed alert ids are kept in memory for the session. A dismissed id does not come back; a new alert with a new id does.
  - **Selecting:** "Go to <name>" selects the agent in the office (009). "Show message" and choosing a node in the tree select the message's `from` agent and switch to the "Orders" tab with that node focused.
  - Tests in `apps/desktop`: `c125_tabs`, `c125_recompute_every_30s` (fake timers), `c125_proof_off_without_report`, `c125_dismiss_is_sticky`, `c125_go_to_agent_selects`.

### End-to-end (T4)

- **C-126: The order tree with demo agents.** Test `c126_order_tree_shows_demo_orders`: the app starts with `COLMENA_DEMO=1`. Within 60 seconds (the demo emits every message kind within 200 items, about 100 seconds at its default pace, and an order much sooner), `order-tree` has at least one `order-node` with `data-kind="order"`. Clicking `alert-badge` shows `alerts-panel`.
  - The alerts themselves are covered by the unit tests of C-121 only: the demo answers its orders and has no spec report, so it cannot trigger them reliably, and changing the demo would touch `core/`.

## Out of scope, and where it goes

| Item | Where it goes |
| --- | --- |
| **"Out of its lane"** alert (US-07): an agent edits files outside its worktree or its task's folders | A later feature. It needs the full edit path, which the adapters deliberately do not send (005 C-47, 006 C-72), so the check must run in the core or the adapters and reach the UI as a new contract field or event. That is a contracts change (Claude). US-07 is only partly covered until then. |
| Desktop notifications and sounds | Later. |
| Storing alerts and dismissals across restarts | Later, with event storage. |
| Alerts and the order tree in the 3D world | Later; the world shows envelopes (feature 012). |
| Changing the alert thresholds from the UI | Later; the defaults are fixed in v1. |
