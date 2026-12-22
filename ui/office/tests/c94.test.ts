import { describe, expect, it } from "vitest";
import { layoutTimeline, type RosterAgent } from "../src/index.ts";
import { event, message } from "./helpers.ts";

function rosterAgent(id: string, name: string): RosterAgent {
  return {
    id,
    kind: "cursor",
    name,
    activity: "idle",
    group: "idle",
    lastText: "",
    lastTime: 0,
    eventCount: 1,
    stale: false,
  };
}

const start = 0;
const end = 1000;
const width = 500;
const rowHeight = 28;

describe("c94_rows_follow_roster_order", () => {
  it("creates one row per agent in roster order", () => {
    const agents = [
      rosterAgent("a", "A"),
      rosterAgent("b", "B"),
    ];
    const layout = layoutTimeline({
      agents,
      events: [],
      messages: [],
      start,
      end,
      width,
      rowHeight,
    });
    expect(layout.rows.map((r) => r.agentId)).toEqual(["a", "b"]);
    expect(layout.rows[0].y).toBe(rowHeight / 2);
    expect(layout.rows[1].y).toBe(rowHeight + rowHeight / 2);
  });
});

describe("c94_time_to_x", () => {
  it("maps start, middle and end times to x coordinates", () => {
    const agents = [rosterAgent("a", "A")];
    const layout = layoutTimeline({
      agents,
      events: [
        event({
          id: "e1",
          time: new Date(0).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "e2",
          time: new Date(500).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "e3",
          time: new Date(1000).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
      ],
      messages: [],
      start,
      end,
      width,
      rowHeight,
    });
    const marks = layout.rows[0].marks;
    expect(marks[0].x).toBe(0);
    expect(marks[1].x).toBe(250);
    expect(marks[2].x).toBe(500);
  });
});

describe("c94_outside_window_left_out", () => {
  it("ignores events and messages outside the window without counting drops", () => {
    const agents = [rosterAgent("a", "A")];
    const layout = layoutTimeline({
      agents,
      events: [
        event({
          id: "before",
          time: new Date(-1).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "inside",
          time: new Date(500).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "after",
          time: new Date(1001).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "bad",
          time: "not-a-time",
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
        event({
          id: "unknown",
          time: new Date(100).toISOString(),
          agent: { id: "z", kind: "cursor", name: "Z" },
        }),
      ],
      messages: [
        message({
          id: "m-out",
          time: new Date(2000).toISOString(),
          from: "a",
          to: "a",
        }),
      ],
      start,
      end,
      width,
      rowHeight,
    });
    expect(layout.rows[0].marks.map((m) => m.eventId)).toEqual(["inside"]);
    expect(layout.arrows).toHaveLength(0);
    expect(layout.droppedMarks).toBe(0);
    expect(layout.droppedArrows).toBe(0);
  });
});

describe("c94_arrows_between_rows", () => {
  it("draws arrows between distinct rows at message time", () => {
    const agents = [rosterAgent("a", "A"), rosterAgent("b", "B")];
    const layout = layoutTimeline({
      agents,
      events: [],
      messages: [
        message({
          id: "m1",
          time: new Date(400).toISOString(),
          from: "a",
          to: "b",
          kind: "order",
          text: "go",
        }),
      ],
      start,
      end,
      width,
      rowHeight,
    });
    expect(layout.arrows).toHaveLength(1);
    const arrow = layout.arrows[0];
    expect(arrow.fromId).toBe("a");
    expect(arrow.toId).toBe("b");
    expect(arrow.y1).toBe(layout.rows[0].y);
    expect(arrow.y2).toBe(layout.rows[1].y);
    expect(arrow.x).toBe(200);
  });
});

describe("c94_self_message_left_out", () => {
  it("omits messages where from equals to", () => {
    const agents = [rosterAgent("a", "A")];
    const layout = layoutTimeline({
      agents,
      events: [],
      messages: [
        message({
          id: "m1",
          time: new Date(100).toISOString(),
          from: "a",
          to: "a",
        }),
      ],
      start,
      end,
      width,
      rowHeight,
    });
    expect(layout.arrows).toHaveLength(0);
  });
});

describe("c94_caps", () => {
  it("drops oldest marks and arrows when caps are exceeded", () => {
    const agents = [rosterAgent("a", "A"), rosterAgent("b", "B")];
    const events = [];
    for (let i = 0; i < 501; i++) {
      events.push(
        event({
          id: `e${i}`,
          time: new Date(i + 1).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
      );
    }
    const messages = [];
    for (let i = 0; i < 1001; i++) {
      messages.push(
        message({
          id: `m${i}`,
          time: new Date(i + 1).toISOString(),
          from: "a",
          to: "b",
        }),
      );
    }
    const layout = layoutTimeline({
      agents,
      events,
      messages,
      start: 0,
      end: 2000,
      width,
      rowHeight,
    });
    expect(layout.rows[0].marks).toHaveLength(500);
    expect(layout.droppedMarks).toBe(1);
    expect(layout.arrows).toHaveLength(1000);
    expect(layout.droppedArrows).toBe(1);
    expect(layout.rows[0].marks[0].eventId).toBe("e1");
    expect(layout.arrows[0].messageId).toBe("m1");
  });
});