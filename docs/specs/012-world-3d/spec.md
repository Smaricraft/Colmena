# Feature 012: Simple 3D world

- **Status:**
  - T1 can start now: it needs nothing that is not on `master`.
  - T2, T3 and T4 need T1.
  - T5 also needs feature 009 T5 (the office in the app).
  - T6 needs T5.
- **Stories:** US-01, US-12.
- **Decisions:** none new. It follows the pattern of feature 009: a presentational package with its own input types, wired by the app.

## Summary

The 3D world tells the user **what is happening** at a glance, without reading anything technical (`docs/vision.md`, "The 3D world"). It is an office building:

- the **floor** is the project. In v1 there is one floor, named after the open repository;
- each **room** is a task, which in feature 007 means one worktree. Agents with no task stand in the **lobby**;
- each **character** is an agent or a subagent. A subagent with no task of its own goes to its parent's room;
- what a character does has a fixed meaning, its **posture**, taken from its activity;
- an **envelope** flies from one character to another when a message is sent.

Clicking a character, or choosing it in the agent list next to the world, opens a **floating card** with its task, branch, last action and criteria. A button on the card opens the office with that agent selected.

The components live in a new pnpm package, `@colmena/world`, in `ui/world/`. Like `@colmena/office`, they are presentational: plain data in, no Tauri, no contracts. The package does not depend on `@colmena/office`, so the two can be built in parallel. The app (T5) passes the roster and messages of feature 009 straight in; a type test checks that they fit.

The world is low-poly and every element means something. There are no textures, no scenery and no audio.

## Trust model

As in feature 009: every name and text is untrusted and shown as plain text only. The package's ESLint config has the same rules against raw HTML (`react/no-danger`, and `no-restricted-properties` for `innerHTML` and `outerHTML`). Volume is capped by the pure functions (C-104, C-105).

## Input types

In `ui/world/src/model/`, with no React or three.js import:

```ts
export type WorldAgent = {
  id: string;
  kind: string;        // an agent kind of the contracts, or an unknown value
  name: string;
  activity: string;    // an activity of the contracts, or an unknown value
  lastText: string;
  task?: string;
  branch?: string;
  parentId?: string;
};

export type WorldMessage = {
  id: string;
  time: string;        // RFC 3339, UTC
  from: string;
  to: string;
  kind: string;        // order, question, delivery, notice, or an unknown value
};
```

Feature 009's `RosterAgent` is assignable to `WorldAgent`, and `OfficeMessage` to `WorldMessage`. Kinds and activities are plain strings here, so the world never breaks on a value it does not know.

**Postures.** Each activity gives one posture and at most one marker:

| Activity | Posture | Marker |
| --- | --- | --- |
| `editing` | `typing` (sitting at a desk) | none |
| `running` | `typing` | none |
| `reading` | `magnifier` (standing with a magnifying glass) | none |
| `planning` | `whiteboard` | none |
| `delegating` | `whiteboard` | none |
| `waiting_permission` | `sitting` | `question` (yellow question mark) |
| `failed` | `standing` | `cross` (red cross) |
| `idle` | `sofa` (in the rest area of the room) | none |
| any other value | `standing` | none |

**Labels.** The activity and kind labels are the ones in feature 009's tables, copied into this package (`activityLabel`, `agentKindLabel`, with the same fallbacks: the raw string, and "Other agent").

**Message colours.** `order` blue `#2563eb`, `question` yellow `#eab308`, `delivery` green `#16a34a`, `notice` grey `#6b7280`, any other value grey.

## Acceptance criteria

Criterion ids continue from feature 009. Every criterion needs a test whose name or doc comment contains its id.

Tests use Vitest. Pure functions are tested directly. Scene components are tested with `@react-three/test-renderer`, by the names and `userData` of the three.js objects, never by pixels. DOM components use Testing Library and `@testing-library/user-event`. As in 009, `vitest.config.ts` sets `TZ=UTC`.

### Package and pure functions (T1)

- **C-103: The package.** `ui/world/` is the pnpm package `@colmena/world`.
  - It follows C-91 of feature 009: `private`, `"type": "module"`, its own `package.json`, `tsconfig.json`, Vitest config and ESLint config with the raw-HTML rules, `lint` and `test` scripts like `apps/desktop`, everything public exported from `src/index.ts`, and the regenerated `pnpm-lock.yaml` committed with each new dependency listed and justified.
  - Peer dependencies: `react` and `react-dom` 19, `three`, `@react-three/fiber` 9, and `@react-three/drei` (allowed only for its `Html` component, C-107). The same are dev dependencies for the tests, plus `@react-three/test-renderer` 9 (the line that matches R3F 9 and React 19) and `@types/three` at the same minor version as `three`.
  - It does not depend on `@tauri-apps/*`, the contracts, `@colmena/shared` or `@colmena/office`.
  - **Placeholders:** T1 also writes every later component as a placeholder with its final props, so T2, T3 and T4 never touch the same file:
    - `src/scene/Character.tsx`: `{ placed: PlacedAgent, selected: boolean, onSelect(id: string), reducedMotion: boolean }`, rendering a group named `agent-<id>` that holds one box. T3 replaces its insides;
    - `src/scene/Envelope.tsx`: `{ flight: Flight }`, rendering one box named `envelope-<messageId>`. T3 replaces its insides;
    - `src/components/AgentList.tsx`: `{ layout: WorldLayout, agents: readonly WorldAgent[], messages: readonly WorldMessage[], now: number, selectedId?: string, onSelect(id: string) }`, rendering an empty `data-testid="world-agent-list"`. T4 replaces its insides;
    - `src/components/WorldCard.tsx`: `{ agent: WorldAgent, criteria: readonly string[], onOpenInOffice(id: string), onClose() }`, rendering an empty `data-testid="world-card"`. T4 replaces its insides;
    - `hasWebGL` in `src/webgl.ts` and `usePrefersReducedMotion` in `src/hooks/usePrefersReducedMotion.ts`, as placeholders returning `false`, for T2;
    - one empty CSS file per DOM component, imported by it: `WorldView.css`, `AgentList.css` and `WorldCard.css`, with class names prefixed `colmena-world-`. Each later task edits only its own component's CSS file.
  - **Exports:** T1 exports every public name of the package from `src/index.ts`, placeholders included: the types, `layoutBuilding`, `envelopeFlights`, `useSeenMessages`, `makeSampleWorld`, `hasWebGL`, `usePrefersReducedMotion`, `WorldView`, `WorldScene`, `Character`, `Envelope`, `AgentList`, `WorldCard`. `hasWebGL`, `usePrefersReducedMotion`, `WorldView` and `WorldScene` are placeholders too, for T2. T2, T3 and T4 do not edit `src/index.ts`. `Building` and `FlightDriver` (T2) stay internal and are not exported.
  - **Test files:** each task's tests live in files named after what they test (for example `AgentList.test.tsx`), so tasks never edit the same test file.
  - Tests: `c103_package_exports` (every name in the export list above), and `c103_lint_rejects_raw_html`, as `c91_lint_rejects_raw_html`.

- **C-104: The building layout.** `layoutBuilding(input)` is a pure function. `input` is `{ projectName: string, agents: readonly WorldAgent[] }`. It returns:

  ```ts
  type Posture = "typing" | "magnifier" | "whiteboard" | "sitting" | "standing" | "sofa";
  type Marker = "question" | "cross" | null;
  type Room = {
    id: string;                      // "" for the lobby, else the task id
    kind: "lobby" | "task";
    label: string;
    x: number; z: number;            // centre of the room
    width: 6; depth: 6;
    agentIds: string[];              // the agents placed in this room, in slot order
    overflow: number;                // agents of this room that did not fit
  };
  type PlacedAgent = {
    id: string; roomId: string;
    x: number; z: number;            // world position of the character
    posture: Posture; marker: Marker;
    agent: WorldAgent;
  };
  type WorldLayout = {
    floors: { id: "main"; name: string; rooms: Room[] }[];   // always one floor in v1
    agents: PlacedAgent[];
    droppedRooms: number;            // task rooms beyond the cap
    droppedAgents: number;           // agents beyond the 200 cap, or in dropped rooms
  };
  ```

  - **Input cap:** only the first 200 agents of the input are used. The rest count in `droppedAgents`.
  - **Room of an agent:** its `task`. An empty `task` (`""`) counts as no task, both for the agent and for its parent in the lookup below. With no task, its parent's task when `parentId` names one of the first 200 agents and that agent has a `task` of its own. The lookup is one level only: a grandparent is never used. Otherwise the lobby.
  - **Rooms:** each room has `kind: "lobby" | "task"`. The lobby comes first, with kind `lobby`, id `""` (the empty string) and label "Lobby", only when at least one agent is in it. Task rooms never have an empty id, because an empty `task` counts as no task, so no task room can share the lobby's id, and `PlacedAgent.roomId` is never ambiguous. Then one room per task, with kind `task`, sorted by task id with `localeCompare` and no locale argument, labelled with the task id. At most 32 task rooms, not counting the lobby: the rest are dropped, counted in `droppedRooms`, and their agents counted in `droppedAgents`.
  - **Grid:** with `n` rooms, `cols = ceil(sqrt(n))`. Room `i` sits at column `i % cols` and row `floor(i / cols)`, with centre `x = col * 7`, `z = row * 7`. Then every room is shifted so that the centre of the grid's bounding box is at `x = 0`, `z = 0`.
  - **Slots:** the agents of a room, sorted by `id`, take slots 0 to 11. Slot `j` is at the room centre plus `x = -2.25 + (j % 4) * 1.5`, `z = -1.5 + floor(j / 4) * 1.5`. Agents beyond 12 are not placed and count in that room's `overflow`, not in `droppedAgents`.
  - **Posture and marker:** from the table above.
  - **Floor name:** `projectName`, or "Project" when it is empty.
  - Tests: `c104_rooms_by_task_and_lobby` (it also checks `kind` and ids, with a task named `lobby` next to the real lobby: the lobby has kind `lobby` and id `""`, the task has kind `task` and id `lobby`, and each agent's `roomId` points to its own room), `c104_subagent_uses_parent_room` (also: an agent with `task: ""` lands in the lobby, and a parent with `task: ""` gives its subagent no room), `c104_grid_centred`, `c104_slots`, `c104_room_overflow`, `c104_room_cap_32`, `c104_agent_cap_200`, `c104_posture_table` (every row, including an unknown activity), `c104_empty_input` (no rooms, no agents).

- **C-105: Envelope flights.** Envelopes fly from the moment the world first **sees** a message, not from the message's own time, so a late message or a clock difference still shows a flight.
  - `envelopeFlights(seen, agents, now)` is a pure function. `seen` is a readonly array of `{ message: WorldMessage, seenAt: number }` (epoch milliseconds), `agents` is `WorldLayout.agents`, and `now` is epoch milliseconds.
  - It returns `{ flights: Flight[], dropped: number }`, where `Flight` is `{ messageId, kind, color, progress, from: {x, z}, to: {x, z}, position: {x, y, z} }`.
  - A message flies while `0 <= now - seenAt < 2500`. `progress = (now - seenAt) / 2500`.
  - `position`: `x` and `z` go linearly from the sender's position to the receiver's; `y = 1.5 + 2 * sin(PI * progress)`.
  - **Dropped:** a flying message whose `from` or `to` is not a placed agent, or whose `from` equals its `to`, is left out and counted in `dropped`.
  - **Cap:** at most 16 flights at once. The ones with the latest `seenAt` are kept, ties broken by keeping the greater message id; the others count in `dropped`.
  - **Order:** `flights` is sorted by `seenAt`, oldest first, then by message id.
  - `color` follows the colour table.
  - `useSeenMessages(messages, now)` is a small React hook, also in T1. It keeps a map from message id to the `now` at which that id first appeared in `messages`, and returns the `seen` array for the ids still in `messages`.
    - **First render:** every message already present on the first render is recorded with `seenAt = 0`, so the bus history never flies when the world opens. Only messages that appear later fly.
    - **Forgetting:** an id is forgotten only once it is no longer in `messages`, so a message never flies twice while it is still there.
    - **Cap:** the map holds at most 1,000 ids. Since `messages` holds at most 1,000 items (C-30), this cap is only a guard: when it is hit, the oldest `seenAt` is forgotten first.
  - **Sample data:** `makeSampleWorld(n, now)`, in `src/sample.ts`, returns `{ agents: WorldAgent[], messages: WorldMessage[] }`. `n` is clamped to 1 to 60. It is pure and deterministic for a given `n` and `now`.
    - Agent `k` (1 to `n`): id `sample-<k>`, name `Agent <k>`, kind `other`, task `sample-task-<((k - 1) % 6) + 1>`, no branch, no parent.
    - Its activity is entry `(floor(now / 4000) + k) % 8` of the activity list, in the order of feature 009's `ACTIVITIES` (`editing`, `running`, `reading`, `planning`, `delegating`, `waiting_permission`, `failed`, `idle`). `lastText` is "Sample <activity label>".
    - One message: with `m = floor(now / 3000)`, id `sample-msg-<m>`, time `new Date(m * 3000).toISOString()`, kind `order`, from `sample-<(m % n) + 1>` to `sample-<((m + 1) % n) + 1>`. With `n = 1` the message goes from the agent to itself, so `envelopeFlights` drops it.
  - Tests: `c105_sample_world_deterministic`, `c105_seen_hook_skips_history` (messages present on the first render get `seenAt = 0`), `c105_seen_hook_no_replay` (a message still present after 20 seconds is not seen again), `c105_progress_and_position`, `c105_not_yet_and_finished`, `c105_unknown_or_self_dropped`, `c105_cap_16_keeps_latest`, `c105_colors`, `c105_seen_hook_first_sight` (with `renderHook`).

### Scene: view, canvas and building (T2)

- **C-106: The world view and WebGL.** `WorldView` takes `{ projectName, agents, messages, criteria?: Record<string, string[]>, selectedId?, onSelect(id?: string), onOpenInOffice(id: string), debug?: boolean }`. It passes `onSelect` on to `AgentList`, `WorldScene` and `Character` with a required id, and to the card as `onClose = () => onSelect(undefined)`.
  - It checks WebGL once, with `hasWebGL()`: it creates a `canvas` element and asks for a `webgl2`, then a `webgl` context. jsdom has neither.
  - **With WebGL**, it renders an `@react-three/fiber` `Canvas` holding `WorldScene` (C-107), inside a container `data-testid="world-canvas"`.
  - **Clock and flights:** inside the `Canvas`, a small component `FlightDriver` calls `envelopeFlights(seen, layout.agents, Date.now())` in `useFrame` and passes the flights to `WorldScene`. `WorldView` memoises `layoutBuilding` on `projectName` and `agents`, and gets `seen` from `useSeenMessages(messages, Date.now())`. The DOM parts (agent list, last-message line) re-render once a second.
  - **jsdom:** jsdom has no `matchMedia`, and its `canvas.getContext` is not implemented and logs an error. `hasWebGL` catches any error and returns false, and `usePrefersReducedMotion` returns false when `matchMedia` is missing. Tests stub `getContext` and `matchMedia` instead of relying on jsdom's defaults.
  - **Without WebGL**, it renders `data-testid="world-fallback"` with the text "The 3D view needs WebGL, which is not available here. The agent list and the office still work."
  - In both cases it renders `AgentList` (C-110), and `WorldCard` (C-111) when `selectedId` names an agent of the input, with `criteria[selectedId] ?? []`.
  - **Camera:** a fixed isometric orthographic camera, looking at the origin from `(20, 20, 20)`, with its zoom set so the whole floor fits. There are no orbit controls in v1.
  - **Reduced motion:** when `matchMedia("(prefers-reduced-motion: reduce)")` matches, the canvas uses `frameloop="demand"` and nothing animates (C-108, C-109).
  - **Debug:** when `debug` is true, an fps counter, `data-testid="world-fps"`, shows the frames per second averaged over the last second.
  - Tests: `c106_fallback_without_webgl` (jsdom), `c106_canvas_with_webgl` (with `hasWebGL` mocked to true and the `Canvas` mocked), `c106_reduced_motion_demand`, `c106_no_flights_when_reduced` (`FlightDriver` passes no flights to `WorldScene` when motion is reduced).

- **C-107: The building.** `WorldScene` takes `{ layout, flights, selectedId?, onSelect(id), reducedMotion }`. It holds the building, the characters (C-108) and the envelopes (C-109).
  - A floor slab, a mesh named `floor-main`, under all rooms.
  - Each room is a group named `room-<index>-<label>`, where `<index>` is its position in the layout's room list, at its `x`, `z`. The index keeps names unique and readable whatever the labels are. The group has a floor tile and low walls on two sides, so the inside stays visible from the camera. The lobby's floor tile has a different colour from task rooms. The lobby is recognised by `kind: "lobby"`, never by its id or label, so a task named `lobby` or `Lobby` keeps the task colour.
  - Each room has a label with its `label` text, using drei's `Html` inside a group named `label-<index>-<label>`. When a room has `overflow > 0`, the label also shows `+N`.
  - Lights: one ambient and one directional light. No shadows in v1.
  - Tests mock drei with `vi.mock("@react-three/drei", ...)`, replacing `Html` with a plain group that renders its text as `userData.text`, because drei's `Html` needs a DOM root the test renderer does not have, and importing drei in jsdom is slow. Tests: `c107_floor_and_rooms` (one `room-<index>-<label>` per room, at its position), `c107_labels` (one `label-<index>-<label>` per room, with `+N` on overflow), `c107_lobby_colour_by_kind` (a `kind: "lobby"` room gets the lobby colour, and a `kind: "task"` room gets the task colour even when its id is `lobby` or its label is `Lobby`).

### Characters and envelopes (T3)

- **C-108: Characters.** Each placed agent is a group named `agent-<id>` at its `x`, `z`, with `userData.posture` and `userData.agentId`.
  - Built from primitives only: a capsule or cylinder body and a sphere head, coloured by agent kind (one fixed colour per known kind, grey for others).
  - Each posture has its own pose and prop: a desk for `typing`, a small magnifier for `magnifier`, a board for `whiteboard`, a chair for `sitting`, nothing for `standing`, a sofa for `sofa`. Each prop is a mesh named `prop-<posture>`.
  - A marker floats above the head: a mesh named `marker-question` in yellow, or `marker-cross` in red.
  - The selected agent has a ring on the floor, a mesh named `selection-ring`.
  - Clicking a character calls `onSelect(id)`.
  - **Animation:** `typing` bobs gently and markers turn slowly, through `useFrame`. With `reducedMotion`, nothing moves.
  - Tests: `c108_one_group_per_agent`, `c108_posture_props`, `c108_markers`, `c108_selection_ring`, `c108_click_selects` (with the test renderer's `renderer.fireEvent(object, "onClick")`), `c108_no_animation_when_reduced` (positions unchanged after advancing frames).

- **C-109: Envelopes.** Each flight is a small box mesh named `envelope-<messageId>` at its `position`, with `userData.kind` and its `color`.
  - Without `reducedMotion`, `FlightDriver` (C-106) recomputes the flights every frame. With it, flights are not drawn at all, and the agent list shows the latest message instead (C-110).
  - Tests: `c109_envelope_per_flight`, `c109_color_by_kind`. Hiding flights under reduced motion is tested in T2, by `c106_no_flights_when_reduced`.

### Agent list and card (T4)

- **C-110: The agent list.** A visible side panel next to the world, `data-testid="world-agent-list"`, with the heading "Agents".
  - One `<button>` per agent of the input, `data-testid="world-agent"` with `data-agent-id`, showing the name and the activity label, plus "waiting for you" or "failed" next to agents with a marker. Agents are grouped by room, under the room label.
  - Clicking a button, or pressing Enter or Space on it, calls `onSelect(id)`. The selected one has `aria-pressed="true"`.
  - Agents that were not placed are still listed, so nobody is hidden: room overflow agents under their room, and agents of dropped rooms or past the 200 cap in a last group, "Not shown in the world".
  - When the most recent message is less than 10 seconds old, a line, `data-testid="world-last-message"`, says "<sender name> to <receiver name>: <kind>". This is the only message cue under reduced motion.
  - With no agents: "No agents yet. Start a task or turn on demo mode."
  - **Plain text:** test `c110_text_is_plain`, as `c96_text_is_plain` in feature 009.
  - Tests: `c110_grouped_by_room`, `c110_select_by_click_and_keyboard`, `c110_lists_unplaced_agents` (room overflow, and the "Not shown in the world" group), `c110_last_message_line`, `c110_empty_state`.

- **C-111: The floating card.** `WorldCard` is a DOM overlay over the world, `data-testid="world-card"`, with `role="dialog"`, `aria-modal="false"` and `aria-labelledby` pointing at the agent's name.
  - It shows: the name, the kind label, the activity label, the task and branch when present, the last action (`lastText`), and its `criteria` as a list. With no criteria it says "No criteria yet."
  - A button "Open in office" calls `onOpenInOffice(id)`.
  - A "Close" button, or Escape, calls `onClose()`.
  - When it opens, focus moves to the card's heading. When it closes, focus goes back to the element that opened it, when that element still exists.
  - **Plain text:** test `c111_text_is_plain`.
  - Tests: `c111_shows_agent_details`, `c111_no_criteria_yet`, `c111_open_in_office`, `c111_close_and_escape`, `c111_focus_moves_and_returns`.

### Wiring in the app (T5)

- **C-112: World and office in the app.** `apps/desktop` adds `@colmena/world` as a workspace dependency.
  - A switch at the top of the app, two buttons "World" and "Office" with `aria-pressed`, `data-testid="view-world"` and `view-office`. The choice is kept in `localStorage` under `colmena.view`. The default is the world.
  - The world is loaded with `React.lazy` only when it is first shown, so three.js does not slow down the office.
  - **Dependencies:** `apps/desktop` adds `three`, `@react-three/fiber` and `@react-three/drei` itself, at the versions `@colmena/world` uses, because they are peer dependencies there. The PR commits the regenerated lockfile.
  - The app passes 009's roster (`buildRoster`) as `agents`, the bus messages as `messages`, and the open repository's folder name as `projectName` ("Project" when none is open).
  - "Open in office" selects that agent in the office and switches to the office view. The selection is shared by both views.
  - **Type check:** test `c112_types_assignable` checks at compile time, as in C-101, that `RosterAgent` is assignable to `WorldAgent` and `OfficeMessage` to `WorldMessage`.
  - **Debug and sample:** with `?debug` in the URL, the world gets `debug`. With `?sample=N` (1 to 60), the world shows `N` sample agents spread over 6 tasks, cycling through every activity every few seconds, instead of the bus. It uses `makeSampleWorld` from C-105.
  - Tests in `apps/desktop`: `c112_types_assignable`, `c112_switch_remembers_view`, `c112_open_in_office_selects_agent` (with `WorldView` mocked).

### End-to-end (T6)

- **C-113: The world with demo agents.** Test `c113_world_shows_demo_agents`: the app starts with `COLMENA_DEMO=1`. Within 5 seconds:
  - clicking `view-world` shows `world-agent-list` with at least 2 `world-agent` items;
  - either `world-canvas` or `world-fallback` is visible. The test does not require WebGL, because CI runners may not have it;
  - clicking the first `world-agent` shows `world-card` with that agent's name;
  - clicking "Open in office" shows the office's `agent-header` (C-99) with the same name.

### Manual (C-114)

- **C-114: Smooth with 30 agents.** On David's laptop, the release build opened with `?sample=30&debug` shows at least 30 fps on `world-fps` for one minute, with motion not reduced. This sets the "how many agents at once" limit from the vision's open questions. The result, with the laptop model, goes in `docs/specs/manual-criteria.md`.

## Out of scope

| Item | Where it goes |
| --- | --- |
| Several repositories as several floors | A later feature; the layout already returns a list of floors. |
| The criteria traffic light on each room's wall | After feature 011 T7. |
| Orbit, pan and free camera | Later, if users ask for it. |
| Textures, scenery, drone, audio | Not planned (`docs/vision.md`, "Agent Atelier as a reference": heavy realistic scenery is what we do not repeat). |
| Walking animations between rooms | Later. |
