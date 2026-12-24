# Feature 009: plan

## Package layout

```
ui/office/
  package.json          @colmena/office, private, type module
  tsconfig.json
  vitest.config.ts      jsdom environment, setup file for jest-dom
  eslint.config.js      as apps/desktop, plus eslint-plugin-react (react/no-danger)
                        and no-restricted-properties for innerHTML / outerHTML
  src/
    index.ts            public exports only
    model/              no React import
      types.ts          the view-model types of the spec
      lists.ts          ACTIVITIES, AGENT_KINDS, EVENT_KINDS, MESSAGE_KINDS
      labels.ts         stateGroup, activityLabel, agentKindLabel
      time.ts           parseTime, relative time text
      roster.ts         buildRoster (C-93)
      timeline.ts       layoutTimeline (C-94)
    components/
      OfficeShell.tsx   C-95
      AgentRoster.tsx   C-96
      Timeline.tsx      C-97
      TimelinePanel.tsx C-98
      AgentPanel.tsx    C-99, C-100
      office.css        plain CSS, class names prefixed `colmena-office-`
  tests/                or files next to the source, as the author prefers
```

- **Styling:** plain CSS imported by the components. No CSS framework, no CSS-in-JS dependency. Colours come from CSS custom properties on `.colmena-office`, so a theme can change them later.
- **Build:** the package is consumed from source by Vite in `apps/desktop` (`"main"` and `"types"` point at `src/index.ts`). There is no separate build step, so `pnpm --filter @colmena/desktop build` covers it.
- **Dependencies:** runtime, none besides the React peer. Dev: `vitest`, `jsdom`, `@testing-library/react`, `@testing-library/jest-dom`, `@testing-library/user-event` (required for the keyboard tests), `typescript`, `eslint`, `typescript-eslint`, `eslint-plugin-react`, `eslint-plugin-react-hooks`. The PR lists each one.

## Pure functions first

T1 is pure TypeScript with unit tests. It fixes the data every component draws, so T2, T3 and T4 only render. This makes T2 to T4 small and independent of each other: they touch different component files and only add exports to `src/index.ts`.

## Time

Every function that needs the current time takes `now` as an argument. Components get it from a prop (`AgentRoster`) or own a timer (`TimelinePanel`), which tests drive with Vitest fake timers.

## Wiring (T5)

```
@colmena/shared  useBusItems()  ──►  events: Event[], messages: Message[]
                                      │  (assignable to OfficeEvent / OfficeMessage)
apps/desktop  App.tsx  ──►  buildRoster(events, now)
                       ──►  OfficeShell
                              tasks:          <TasksPanel/> (007 T3) or undefined
                              agent:          <AgentRoster/> + <AgentPanel/>
                              communications: <TimelinePanel/>
                              spec:           <SpecPanel/> (011 T6, wired by 011 T7)
```

How `useBusItems` exposes events and messages is fixed in feature 003 (C-30). T5 reads that API before wiring, and splits `BusItem`s by their tag if that is what it returns.

`c101_contract_types_assignable` uses Vitest's `expectTypeOf(...).toMatchTypeOf<...>()` in a test file covered by `tsconfig.test.json`, so the `lint` step's `tsc` fails on a mismatch, and the test also runs in `pnpm test`.

## Risks

- **Contracts change after T1.** The type test of C-101 catches it at lint time. The fix is in `ui/office/src/model/`, by whoever owns the change.
- **jsdom and the `parse5` alert (#50).** The package uses the same test environment as `apps/desktop`; if #50 moves the desktop to another version or to `happy-dom`, the office follows in its next PR.
- **SVG in jsdom.** jsdom has no layout, so the timeline tests check attributes and test ids, not pixels. `ResizeObserver` is missing in jsdom; C-97 has a fallback width for that reason.
