import { describe, expect, it } from "vitest";
import {
  alertText,
  DEFAULT_ALERT_SETTINGS,
  detectAlerts,
  worstLight,
} from "../src/model/alerts.ts";
import type { SpecLight } from "../src/model/spec.ts";
import { buildOrderTree, type OrderNode } from "../src/model/orders.ts";
import { message } from "./helpers.ts";

const NOW = Date.parse("2026-12-22T12:00:00Z");

function treeOf(
  messages: Parameters<typeof buildOrderTree>[0],
  now = NOW,
): OrderNode[] {
  return buildOrderTree(messages, now).roots;
}

function unansweredOrder(time: string, id = "o1") {
  return message({
    id,
    time,
    from: "alice",
    to: "bob",
    kind: "order",
    task: "T-1",
  });
}

describe("c121_unanswered_after_threshold", () => {
  it("is not overdue at the threshold and is overdue one millisecond later", () => {
    const orderTime = Date.parse("2026-12-22T11:30:00Z");
    const atThreshold = treeOf([
      unansweredOrder("2026-12-22T11:30:00Z"),
    ]);
    expect(
      detectAlerts({
        tree: atThreshold,
        now: orderTime + 30 * 60_000,
        settings: DEFAULT_ALERT_SETTINGS,
      }),
    ).toEqual([]);

    const after = detectAlerts({
      tree: atThreshold,
      now: orderTime + 30 * 60_000 + 1,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(after).toHaveLength(1);
    expect(after[0]?.id).toBe("unanswered:o1");
    expect(after[0]?.time).toBe(orderTime + 30 * 60_000);
    expect(alertText(after[0]!, (id) => id)).toBe(
      "bob has not delivered the order from alice for 30 minutes.",
    );
  });
});

describe("c121_unanswered_matches_tree_state", () => {
  it("raises one unanswered alert for each overdue order node", () => {
    const roots = treeOf([
      unansweredOrder("2026-12-22T11:00:00Z", "late"),
      unansweredOrder("2026-12-22T11:50:00Z", "fresh"),
      message({
        id: "done",
        time: "2026-12-22T11:00:00Z",
        from: "alice",
        to: "bob",
        kind: "order",
      }),
      message({
        id: "del",
        time: "2026-12-22T11:01:00Z",
        from: "bob",
        to: "alice",
        kind: "delivery",
        reply_to: "done",
      }),
    ]);

    const overdueIds = roots
      .filter((node) => node.state === "overdue")
      .map((node) => node.message.id)
      .sort();
    const alerts = detectAlerts({
      tree: roots,
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    }).filter((alert) => alert.kind === "unanswered_order");
    expect(alerts.map((alert) => alert.messageId).sort()).toEqual(overdueIds);
    expect(overdueIds).toEqual(["late"]);
  });
});

function loopOrder(
  id: string,
  time: string,
  from: string,
  to: string,
  task = "T-loop",
) {
  return message({
    id,
    time,
    from,
    to,
    kind: "order",
    task,
  });
}

describe("c121_loop_alternating_orders", () => {
  it("alerts when alternating orders reach loopCount", () => {
    const roots = treeOf([
      loopOrder("1", "2026-12-22T11:40:00Z", "a", "b"),
      loopOrder("2", "2026-12-22T11:41:00Z", "b", "a"),
      loopOrder("3", "2026-12-22T11:42:00Z", "a", "b"),
      loopOrder("4", "2026-12-22T11:43:00Z", "b", "a"),
    ]);
    const alerts = detectAlerts({
      tree: roots,
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(alerts).toHaveLength(1);
    expect(alerts[0]?.id).toBe("loop:a|b:T-loop");
    expect(alerts[0]?.messageId).toBe("4");
    expect(alertText(alerts[0]!, (id) => id)).toBe(
      "a and b have passed task T-loop back and forth 4 times.",
    );
  });
});

describe("c121_loop_same_direction_does_not_break", () => {
  it("counts A to B, A to B, B to A, A to B as a run of 3", () => {
    const roots = treeOf([
      loopOrder("1", "2026-12-22T11:40:00Z", "a", "b"),
      loopOrder("2", "2026-12-22T11:41:00Z", "a", "b"),
      loopOrder("3", "2026-12-22T11:42:00Z", "b", "a"),
      loopOrder("4", "2026-12-22T11:43:00Z", "a", "b"),
    ]);
    const alerts = detectAlerts({
      tree: roots,
      now: NOW,
      settings: { ...DEFAULT_ALERT_SETTINGS, loopCount: 3 },
    });
    expect(alerts).toHaveLength(1);
    expect(alertText(alerts[0]!, (id) => id)).toBe(
      "a and b have passed task T-loop back and forth 3 times.",
    );

    const below = detectAlerts({
      tree: roots,
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(below.filter((alert) => alert.kind === "loop")).toEqual([]);
  });
});

describe("c121_loop_window_boundary", () => {
  it("includes an order exactly at the window and drops one millisecond older", () => {
    const windowStart = NOW - 30 * 60_000;
    const inside = treeOf([
      loopOrder("1", new Date(windowStart).toISOString(), "a", "b"),
      loopOrder("2", "2026-12-22T11:41:00Z", "b", "a"),
      loopOrder("3", "2026-12-22T11:42:00Z", "a", "b"),
      loopOrder("4", "2026-12-22T11:43:00Z", "b", "a"),
    ]);
    expect(
      detectAlerts({
        tree: inside,
        now: NOW,
        settings: DEFAULT_ALERT_SETTINGS,
      }).some((alert) => alert.kind === "loop"),
    ).toBe(true);

    const outside = treeOf([
      loopOrder("1", new Date(windowStart - 1).toISOString(), "a", "b"),
      loopOrder("2", "2026-12-22T11:41:00Z", "b", "a"),
      loopOrder("3", "2026-12-22T11:42:00Z", "a", "b"),
      loopOrder("4", "2026-12-22T11:43:00Z", "b", "a"),
    ]);
    expect(
      detectAlerts({
        tree: outside,
        now: NOW,
        settings: DEFAULT_ALERT_SETTINGS,
      }).filter((alert) => alert.kind === "loop"),
    ).toEqual([]);
  });
});

describe("c121_no_loop_without_task", () => {
  it("does not raise a loop when orders have no task", () => {
    const roots = treeOf([
      message({
        id: "1",
        time: "2026-12-22T11:40:00Z",
        from: "a",
        to: "b",
        kind: "order",
      }),
      message({
        id: "2",
        time: "2026-12-22T11:41:00Z",
        from: "b",
        to: "a",
        kind: "order",
      }),
      message({
        id: "3",
        time: "2026-12-22T11:42:00Z",
        from: "a",
        to: "b",
        kind: "order",
      }),
      message({
        id: "4",
        time: "2026-12-22T11:43:00Z",
        from: "b",
        to: "a",
        kind: "order",
      }),
    ]);
    expect(
      detectAlerts({
        tree: roots,
        now: NOW,
        settings: DEFAULT_ALERT_SETTINGS,
      }).filter((alert) => alert.kind === "loop"),
    ).toEqual([]);
  });
});

describe("c121_loop_id_stable_as_it_grows", () => {
  it("keeps the same loop id when more orders arrive", () => {
    const first = detectAlerts({
      tree: treeOf([
        loopOrder("1", "2026-12-22T11:40:00Z", "b", "a"),
        loopOrder("2", "2026-12-22T11:41:00Z", "a", "b"),
        loopOrder("3", "2026-12-22T11:42:00Z", "b", "a"),
        loopOrder("4", "2026-12-22T11:43:00Z", "a", "b"),
      ]),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    const grown = detectAlerts({
      tree: treeOf([
        loopOrder("1", "2026-12-22T11:40:00Z", "b", "a"),
        loopOrder("2", "2026-12-22T11:41:00Z", "a", "b"),
        loopOrder("3", "2026-12-22T11:42:00Z", "b", "a"),
        loopOrder("4", "2026-12-22T11:43:00Z", "a", "b"),
        loopOrder("5", "2026-12-22T11:44:00Z", "b", "a"),
      ]),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(first[0]?.id).toBe("loop:a|b:T-loop");
    expect(grown[0]?.id).toBe(first[0]?.id);
    expect(grown[0]?.messageId).toBe("5");
  });
});

function deliveryTree(
  deliveryCriteria: string[],
  orderCriteria: string[],
  deliveryTime = "2026-12-22T11:00:00Z",
) {
  return treeOf([
    message({
      id: "o1",
      time: "2026-12-22T10:50:00Z",
      from: "alice",
      to: "bob",
      kind: "order",
      criteria: orderCriteria,
      task: "T-1",
    }),
    message({
      id: "d1",
      time: deliveryTime,
      from: "bob",
      to: "alice",
      kind: "delivery",
      reply_to: "o1",
      criteria: deliveryCriteria,
      task: "T-1",
    }),
  ]);
}

const REPORT_AT = Date.parse("2026-12-22T11:30:00Z");

describe("c121_proof_union_of_order_and_delivery", () => {
  it("checks the union of the delivery criteria and its nearest order", () => {
    const alerts = detectAlerts({
      tree: deliveryTree(["C-02"], ["C-01"]),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: {
        takenAt: REPORT_AT,
        byCriterion: { "C-01": "green", "C-02": "red" },
      },
    });
    expect(alerts).toHaveLength(1);
    expect(alerts[0]?.id).toBe("proof:d1");
    expect(alertText(alerts[0]!, (id) => id)).toBe(
      "bob delivered without proof: C-02 not green as of the report at 11:30.",
    );
  });
});

describe("c121_proof_empty_criteria_no_alert", () => {
  it("skips a delivery whose criteria union is empty", () => {
    const alerts = detectAlerts({
      tree: deliveryTree([], []),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: { takenAt: REPORT_AT, byCriterion: {} },
    });
    expect(alerts.filter((alert) => alert.kind === "delivery_without_proof")).toEqual(
      [],
    );
  });
});

describe("c121_proof_pending_when_newer_than_report", () => {
  it("does not judge a delivery newer than the report, and judges equal time", () => {
    const newer = detectAlerts({
      tree: deliveryTree(["C-01"], [], "2026-12-22T11:30:01Z"),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: { takenAt: REPORT_AT, byCriterion: { "C-01": "red" } },
    });
    expect(
      newer.filter((alert) => alert.kind === "delivery_without_proof"),
    ).toEqual([]);

    const equal = detectAlerts({
      tree: deliveryTree(["C-01"], [], "2026-12-22T11:30:00Z"),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: { takenAt: REPORT_AT, byCriterion: { "C-01": "red" } },
    });
    expect(equal.some((alert) => alert.id === "proof:d1")).toBe(true);
  });
});

describe("c121_proof_missing_criterion_alerts", () => {
  it("treats a missing criterion as failing", () => {
    const alerts = detectAlerts({
      tree: deliveryTree(["C-99"], []),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: { takenAt: REPORT_AT, byCriterion: { "C-01": "green" } },
    });
    expect(alerts[0]?.id).toBe("proof:d1");
    expect(alertText(alerts[0]!, (id) => id)).toContain("C-99");
  });
});

describe("c121_proof_green_and_manual_pass", () => {
  it("does not alert when every criterion is green or manual", () => {
    const alerts = detectAlerts({
      tree: deliveryTree(["C-01", "C-02"], []),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: {
        takenAt: REPORT_AT,
        byCriterion: { "C-01": "green", "C-02": "manual" },
      },
    });
    expect(
      alerts.filter((alert) => alert.kind === "delivery_without_proof"),
    ).toEqual([]);
  });
});

describe("c121_proof_more_than_10_ids", () => {
  it("lists the first 10 failing ids and then how many more", () => {
    const ids = Array.from({ length: 13 }, (_, i) => `C-${String(i + 1).padStart(2, "0")}`);
    const byCriterion: Record<string, SpecLight> = {};
    for (const id of ids) {
      byCriterion[id] = "red";
    }
    const alerts = detectAlerts({
      tree: deliveryTree(ids, []),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
      lights: { takenAt: REPORT_AT, byCriterion },
    });
    expect(alertText(alerts[0]!, (id) => id)).toBe(
      "bob delivered without proof: C-01, C-02, C-03, C-04, C-05, C-06, C-07, C-08, C-09, C-10 and 3 more not green as of the report at 11:30.",
    );
  });
});

describe("c121_worst_light", () => {
  it("returns the worst light and grey for an empty list", () => {
    expect(worstLight(["green", "yellow", "manual"])).toBe("yellow");
    expect(worstLight(["green", "grey", "yellow"])).toBe("grey");
    expect(worstLight(["red", "grey"])).toBe("red");
    expect(worstLight(["manual", "green"])).toBe("green");
    expect(worstLight([])).toBe("grey");
  });
});

describe("c121_alert_text_with_names", () => {
  it("replaces agent tokens with names", () => {
    const alerts = detectAlerts({
      tree: treeOf([unansweredOrder("2026-12-22T11:00:00Z")]),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(
      alertText(alerts[0]!, (id) => (id === "bob" ? "Bob" : "Alice")),
    ).toBe("Bob has not delivered the order from Alice for 60 minutes.");
  });
});

describe("c121_sorting_and_cap", () => {
  it("sorts newest first then by id and keeps at most 200 alerts", () => {
    const messages = [];
    for (let i = 0; i < 201; i += 1) {
      messages.push(
        unansweredOrder(
          new Date(Date.parse("2026-12-22T10:00:00Z") + i * 1000).toISOString(),
          `o${String(i).padStart(3, "0")}`,
        ),
      );
    }
    const alerts = detectAlerts({
      tree: treeOf(messages),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(alerts).toHaveLength(200);
    expect(alerts[0]?.messageId).toBe("o200");
    expect(alerts[199]?.messageId).toBe("o001");
    expect(alerts.some((alert) => alert.messageId === "o000")).toBe(false);

    const tied = detectAlerts({
      tree: treeOf([
        unansweredOrder("2026-12-22T11:00:00Z", "b"),
        unansweredOrder("2026-12-22T11:00:00Z", "a"),
      ]),
      now: NOW,
      settings: DEFAULT_ALERT_SETTINGS,
    });
    expect(tied.map((alert) => alert.id)).toEqual([
      "unanswered:a",
      "unanswered:b",
    ]);
  });
});
