# Feature 010: plan

## Where the code goes

```
ui/office/src/
  model/
    types.ts       OfficeMessage gains criteria: string[] (C-119)
    orders.ts      buildOrderTree, isOverdue, OrderNode, OrderState (C-120)
    alerts.ts      detectAlerts, Alert, settings defaults (C-121)
  components/
    OrderTree.tsx    + its CSS and test file (C-123)
    AlertsPanel.tsx  + its CSS and test file (C-124)
    AlertBadge.tsx   + its test file (C-124)
apps/desktop/      tabs, badge, timers, dismissals (C-125)
tests/e2e/         c126 (C-126)
```

## Building the tree safely

1. Drop bad times, sort by `(time, id)`, drop duplicate ids, then keep the most recent 2,000 (C-120).
2. Index the kept messages by id.
3. In `(time, id)` order, decide each message's parent once: accept its `reply_to` only if the parent is kept, is not itself, creates no cycle in the parent map so far, and keeps the depth at 16 or less. Checking a cycle is a walk up the parent map, at most 16 steps.
4. Attach children, then sort every level by `(time, id)`.
5. Work out states bottom-up, so "has a delivery descendant" is a single pass.

This is O(n · 16) at worst, with n at most 2,000.

## One rule for "overdue"

`isOverdue` is the only place that compares an order's age with the threshold. The tree calls it to set `overdue`, and `detectAlerts` calls it to raise "unanswered order". A test (`c121_unanswered_matches_tree_state`) checks that the set of overdue nodes equals the set of unanswered alerts.

## Lights

`detectAlerts` takes a snapshot of lights, not the report itself, so the alerts do not depend on the report's shape. The app builds `byCriterion` from the 011 report it already holds, and passes the time it arrived as `takenAt`.

## Risks

- **Noise.** A team that never delivers through messages would see many "unanswered order" alerts. Dismissing is per session in v1; thresholds become settings later.
- **Demo coverage.** The demo cannot trigger the alerts, so they rely on unit tests (C-121). That is stated in C-126.
