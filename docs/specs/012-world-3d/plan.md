# Feature 012: plan

## Package layout

```
ui/world/
  package.json          @colmena/world, private, type module
  tsconfig.json
  vitest.config.ts      jsdom, TZ=UTC, jest-dom setup
  eslint.config.js      same rules as ui/office (react/no-danger, no innerHTML/outerHTML)
  src/
    index.ts            public exports only
    sample.ts           makeSampleWorld (C-105)
    model/              no React or three.js import
      types.ts          WorldAgent, WorldMessage, layout types
      labels.ts         activityLabel, agentKindLabel, posture table, colours
      layout.ts         layoutBuilding (C-104)
      flights.ts        envelopeFlights (C-105)
    webgl.ts            hasWebGL (C-106)
    hooks/
      useSeenMessages.ts         C-105
      usePrefersReducedMotion.ts C-106
    scene/              three.js objects, inside the Canvas
      WorldScene.tsx    C-107
      FlightDriver.tsx  C-106, useFrame clock for the flights
      Building.tsx      C-107
      Character.tsx     C-108
      Envelope.tsx      C-109
    components/         DOM
      WorldView.tsx     C-106
      AgentList.tsx     C-110
      WorldCard.tsx     C-111
      *.css             one file per DOM component, class names prefixed `colmena-world-`
```

## Why a separate package from the office

`@colmena/world` pulls in three.js, which is large. Keeping it apart lets the app load it lazily (C-112), and lets Grok Bot build the world and the office in parallel. The cost is a copy of two small label tables, which C-112's type test keeps honest at the type level. If more is shared later, a small model package can be split out then.

## Testing three.js without a GPU

- Pure functions (layout, flights, sample) carry most of the logic and are tested directly.
- Scene components are rendered with `@react-three/test-renderer`, which needs no WebGL. Tests find objects by `name` and read `userData`, positions and material colours.
- `WorldView` is tested in jsdom, where `hasWebGL()` is false, so the fallback path is the default one. The canvas path is tested with `hasWebGL` and `Canvas` mocked.
- drei's `Html` needs a DOM root that the test renderer does not have, so tests may mock it as a plain group.

## Wiring (T5)

```
apps/desktop
  view switch (localStorage "colmena.view")
    Office  -> @colmena/office (feature 009)
    World   -> React.lazy(() => import("@colmena/world")).WorldView
                 agents    = buildRoster(events, now).agents
                 messages  = bus messages
                 criteria  = {} until a later feature links agents to criteria
  shared selection: selectedAgentId, used by both views
```

## Risks

- **Bundle size.** three.js and R3F add several hundred KB. Lazy loading keeps it off the office's start-up path.
- **WebGL in WebView2.** Usually available on Windows (hardware or WARP). The fallback and the always-visible agent list keep the app usable without it, and the e2e test does not depend on it.
- **Performance.** C-114 measures it on David's laptop. If 30 agents are not smooth, the next step is instanced meshes for bodies and heads.
