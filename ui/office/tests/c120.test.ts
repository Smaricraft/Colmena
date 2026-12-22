import { describe, expect, it } from "vitest";
import {
  buildOrderTree,
  DEFAULT_ORDER_SETTINGS,
  isOverdue,
  type OrderNode,
} from "../src/model/orders.ts";
import { message } from "./helpers.ts";

const NOW = Date.parse("2026-12-22T12:00:00Z");

function ids(nodes: OrderNode[]): string[] {
  return nodes.map((node) => node.message.id);
}

function childIds(node: OrderNode): string[] {
  return node.children.map((child) => child.message.id);
}

describe("c120_links_and_roots", () => {
  it("nests replies under their parent and leaves unlinked messages as roots", () => {
    const { roots, dropped } = buildOrderTree(
      [
        message({
          id: "o1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
        message({
          id: "q1",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "question",
          reply_to: "o1",
        }),
        message({
          id: "d1",
          time: "2026-12-22T10:02:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          reply_to: "o1",
        }),
        message({
          id: "n1",
          time: "2026-12-22T10:03:00Z",
          from: "a",
          to: "b",
          kind: "notice",
        }),
      ],
      NOW,
    );

    expect(dropped).toBe(0);
    expect(ids(roots)).toEqual(["o1", "n1"]);
    expect(childIds(roots[0]!)).toEqual(["q1", "d1"]);
    expect(roots[0]?.state).toBe("delivered");
    expect(roots[1]?.state).toBeNull();
  });
});

describe("c120_unknown_reply_is_root", () => {
  it("makes a message a root when reply_to names an unknown id", () => {
    const { roots } = buildOrderTree(
      [
        message({
          id: "q1",
          time: "2026-12-22T10:00:00Z",
          from: "b",
          to: "a",
          kind: "question",
          reply_to: "missing",
        }),
      ],
      NOW,
    );
    expect(ids(roots)).toEqual(["q1"]);
    expect(roots[0]?.children).toEqual([]);
  });
});

describe("c120_self_reply_is_root", () => {
  it("refuses a reply_to that names the message itself", () => {
    const { roots } = buildOrderTree(
      [
        message({
          id: "o1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          reply_to: "o1",
        }),
      ],
      NOW,
    );
    expect(ids(roots)).toEqual(["o1"]);
  });
});

describe("c120_two_cycle_example", () => {
  it("keeps B as a root with A as its child", () => {
    const { roots } = buildOrderTree(
      [
        message({
          id: "A",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "question",
          reply_to: "B",
        }),
        message({
          id: "B",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "question",
          reply_to: "A",
        }),
      ],
      NOW,
    );
    expect(ids(roots)).toEqual(["B"]);
    expect(childIds(roots[0]!)).toEqual(["A"]);
  });
});

describe("c120_depth_chain_of_20", () => {
  it("caps a chain at depth 16 and starts a new root at message 17", () => {
    const messages = [];
    for (let k = 1; k <= 20; k += 1) {
      messages.push(
        message({
          id: `m${k}`,
          time: `2026-12-22T10:00:${String(k).padStart(2, "0")}Z`,
          from: "a",
          to: "b",
          kind: "notice",
          reply_to: k === 1 ? undefined : `m${k - 1}`,
        }),
      );
    }

    const { roots } = buildOrderTree(messages, NOW);
    expect(ids(roots)).toEqual(["m1", "m17"]);

    let node = roots[0]!;
    for (let k = 2; k <= 16; k += 1) {
      expect(childIds(node)).toEqual([`m${k}`]);
      node = node.children[0]!;
    }
    expect(node.children).toEqual([]);

    node = roots[1]!;
    for (let k = 18; k <= 20; k += 1) {
      expect(childIds(node)).toEqual([`m${k}`]);
      node = node.children[0]!;
    }
    expect(node.children).toEqual([]);
  });
});

describe("c120_duplicate_ids", () => {
  it("keeps the first message in (time, id) order and counts the rest as dropped", () => {
    const { roots, dropped } = buildOrderTree(
      [
        message({
          id: "same",
          time: "2026-12-22T10:01:00Z",
          from: "a",
          to: "b",
          kind: "notice",
          text: "later",
        }),
        message({
          id: "same",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "notice",
          text: "earlier",
        }),
      ],
      NOW,
    );
    expect(dropped).toBe(1);
    expect(roots).toHaveLength(1);
    expect(roots[0]?.message.text).toBe("earlier");
  });
});

describe("c120_bad_time_parent_is_root", () => {
  it("ignores a parent with a bad time and leaves the child as a root", () => {
    const { roots, dropped } = buildOrderTree(
      [
        message({
          id: "parent",
          time: "yesterday",
          from: "a",
          to: "b",
          kind: "order",
        }),
        message({
          id: "child",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          reply_to: "parent",
        }),
      ],
      NOW,
    );
    expect(dropped).toBe(0);
    expect(ids(roots)).toEqual(["child"]);
  });
});

describe("c120_order_states", () => {
  it("marks orders delivered, overdue or open", () => {
    const delivered = buildOrderTree(
      [
        message({
          id: "o1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
        message({
          id: "d1",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          reply_to: "o1",
        }),
      ],
      NOW,
    );
    expect(delivered.roots[0]?.state).toBe("delivered");

    const overdue = buildOrderTree(
      [
        message({
          id: "o2",
          time: "2026-12-22T11:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
      ],
      NOW,
    );
    expect(overdue.roots[0]?.state).toBe("overdue");

    const open = buildOrderTree(
      [
        message({
          id: "o3",
          time: "2026-12-22T11:50:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
      ],
      NOW,
    );
    expect(open.roots[0]?.state).toBe("open");
  });
});

describe("c120_question_states", () => {
  it("marks a question answered when it has a child, otherwise open", () => {
    const open = buildOrderTree(
      [
        message({
          id: "q1",
          time: "2026-12-22T10:00:00Z",
          from: "b",
          to: "a",
          kind: "question",
        }),
      ],
      NOW,
    );
    expect(open.roots[0]?.state).toBe("open");

    const answered = buildOrderTree(
      [
        message({
          id: "q2",
          time: "2026-12-22T10:00:00Z",
          from: "b",
          to: "a",
          kind: "question",
        }),
        message({
          id: "n1",
          time: "2026-12-22T10:01:00Z",
          from: "a",
          to: "b",
          kind: "notice",
          reply_to: "q2",
        }),
      ],
      NOW,
    );
    expect(answered.roots[0]?.state).toBe("answered");
  });
});

describe("c120_is_overdue_only_for_orders", () => {
  it("returns false for questions and other kinds even when old", () => {
    const { roots } = buildOrderTree(
      [
        message({
          id: "q1",
          time: "2026-12-22T10:00:00Z",
          from: "b",
          to: "a",
          kind: "question",
        }),
        message({
          id: "n1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "notice",
        }),
      ],
      NOW,
    );
    expect(isOverdue(roots[0]!, NOW, DEFAULT_ORDER_SETTINGS)).toBe(false);
    expect(isOverdue(roots[1]!, NOW, DEFAULT_ORDER_SETTINGS)).toBe(false);
  });
});

describe("c120_sorting", () => {
  it("sorts roots and children by time then id, oldest first", () => {
    const { roots } = buildOrderTree(
      [
        message({
          id: "b",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
        message({
          id: "a",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
        }),
        message({
          id: "c2",
          time: "2026-12-22T10:02:00Z",
          from: "b",
          to: "a",
          kind: "notice",
          reply_to: "a",
        }),
        message({
          id: "c1",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "notice",
          reply_to: "a",
        }),
      ],
      NOW,
    );
    expect(ids(roots)).toEqual(["a", "b"]);
    expect(childIds(roots[0]!)).toEqual(["c1", "c2"]);
  });
});

describe("c120_cap_2000", () => {
  it("keeps the 2000 most recent messages and counts the rest as dropped", () => {
    const messages = [];
    const start = Date.parse("2026-12-22T00:00:00Z");
    for (let i = 0; i < 2001; i += 1) {
      messages.push(
        message({
          id: `m${String(i).padStart(4, "0")}`,
          time: new Date(start + i * 1000).toISOString(),
          from: "a",
          to: "b",
          kind: "notice",
        }),
      );
    }
    const { roots, dropped } = buildOrderTree(messages, NOW);
    expect(dropped).toBe(1);
    expect(roots).toHaveLength(2000);
    expect(roots[0]?.message.id).toBe("m0001");
    expect(roots[1999]?.message.id).toBe("m2000");
  });
});
