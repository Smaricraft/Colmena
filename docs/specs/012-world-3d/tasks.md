# Feature 012: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#57). Package, input types, layout, flights and sample data | Grok Bot Coder (then `ui`) | `grokbot/feat-world-model` | `ui/world/` (model, hooks, `sample.ts`, every placeholder component and CSS file, `src/index.ts`) | C-103 to C-105 | — |
| T2. World view, canvas and building | Grok Bot Coder (then `ui`) | `grokbot/feat-world-building` | `ui/world/src/components/WorldView.tsx` and `.css`, `src/scene/WorldScene.tsx`, `src/scene/Building.tsx`, `src/scene/FlightDriver.tsx`, `src/hooks/usePrefersReducedMotion.ts`, `src/webgl.ts` | C-106, C-107 | T1 |
| T3. Characters and envelopes | Grok Bot Coder (then `ui`) | `grokbot/feat-world-characters` | `ui/world/src/scene/Character.tsx`, `src/scene/Envelope.tsx` | C-108, C-109 | T1 |
| T4. Agent list and floating card | Grok Bot Coder (then `ui`) | `grokbot/feat-world-card` | `ui/world/src/components/AgentList.tsx` and `.css`, `src/components/WorldCard.tsx` and `.css` | C-110, C-111 | T1 |
| T5. World and office in the app | Cursor (`ui`; Composer or Grok only) | `cursor/world-in-app` | `apps/desktop/` | C-112 | T1 to T4, 009 T5 |
| T6. End-to-end world test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-world` | `tests/e2e/` | C-113 | T5 |

## Notes

- **Grok Bot gating**, as in feature 009: only T1 gets the `grokbot` label at first. The orchestrator adds it to T2, T3 and T4 after T1 merges. Those three touch different files.
- **T2, T3 and T4 never share a file.** T1 writes every later component as a placeholder with its final props, exports everything from `src/index.ts` (C-103). T2, T3 and T4 only replace the insides of their own files, including their own CSS file, and put their tests in files named after their components.
- **Module owner.** AGENTS.md names Cursor as the primary for `ui/world/`, and the vision names Grok Bot as its overnight fallback. Giving T1 to T4 to Grok Bot is deliberate, as in feature 009.
- **T1 starts from nothing:** `ui/world/` does not exist on `master` yet.
- Each PR ends its description with a status line (AGENTS.md, definition of done) and, when it adds dependencies, commits the regenerated `pnpm-lock.yaml`.
- C-114 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md`.
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-world`.
