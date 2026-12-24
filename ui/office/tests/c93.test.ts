import { describe, expect, it } from "vitest";
import { buildRoster } from "../src/index.ts";
import { event } from "./helpers.ts";

const agent = (id: string, name: string) => ({
  id,
  kind: "cursor" as const,
  name,
});

describe("c93_latest_event_wins", () => {
  it("keeps fields from the newest event per agent", () => {
    const events = [
      event({
        id: "e1",
        time: "2026-12-22T10:00:00Z",
        agent: agent("a1", "Alpha"),
        activity: "idle",
        text: "old",
      }),
      event({
        id: "e2",
        time: "2026-12-22T11:00:00Z",
        agent: agent("a1", "Alpha"),
        activity: "editing",
        text: "new",
        task: "T-1",
      }),
    ];
    const { agents } = buildRoster(events, Date.parse("2026-12-22T12:00:00Z"));
    expect(agents).toHaveLength(1);
    expect(agents[0].activity).toBe("editing");
    expect(agents[0].lastText).toBe("new");
    expect(agents[0].task).toBe("T-1");
    expect(agents[0].eventCount).toBe(2);
  });
});

describe("c93_tie_takes_later_in_array", () => {
  it("prefers the later event when times tie", () => {
    const events = [
      event({
        id: "e1",
        time: "2026-12-22T10:00:00Z",
        agent: agent("a1", "Alpha"),
        text: "first",
      }),
      event({
        id: "e2",
        time: "2026-12-22T10:00:00Z",
        agent: agent("a1", "Alpha"),
        text: "second",
      }),
    ];
    const { agents } = buildRoster(events, Date.parse("2026-12-22T12:00:00Z"));
    expect(agents[0].lastText).toBe("second");
  });
});

describe("c93_bad_time_ignored", () => {
  it("skips events with unparseable times", () => {
    const events = [
      event({
        id: "e1",
        time: "nope",
        agent: agent("a1", "Alpha"),
        text: "bad",
      }),
      event({
        id: "e2",
        time: "2026-12-22T10:00:00Z",
        agent: agent("a1", "Alpha"),
        text: "good",
      }),
    ];
    const { agents } = buildRoster(events, Date.parse("2026-12-22T12:00:00Z"));
    expect(agents).toHaveLength(1);
    expect(agents[0].lastText).toBe("good");
    expect(agents[0].eventCount).toBe(1);
  });
});

describe("c93_stale_only_when_active", () => {
  const now = Date.parse("2026-12-22T12:00:00Z");
  const old = "2026-12-22T11:54:00Z";

  it("marks active agents stale after five minutes quiet", () => {
    const { agents } = buildRoster(
      [
        event({
          id: "e1",
          time: old,
          agent: agent("a1", "Alpha"),
          activity: "editing",
        }),
      ],
      now,
    );
    expect(agents[0].stale).toBe(true);
  });

  it("does not mark idle agents stale", () => {
    const { agents } = buildRoster(
      [
        event({
          id: "e1",
          time: old,
          agent: agent("a1", "Alpha"),
          activity: "idle",
        }),
      ],
      now,
    );
    expect(agents[0].stale).toBe(false);
  });

  it("does not mark waiting agents stale", () => {
    const { agents } = buildRoster(
      [
        event({
          id: "e1",
          time: old,
          agent: agent("a1", "Alpha"),
          activity: "waiting_permission",
        }),
      ],
      now,
    );
    expect(agents[0].stale).toBe(false);
  });
});

describe("c93_group_order", () => {
  it("orders waiting, failed, active, then idle", () => {
    const t = "2026-12-22T10:00:00Z";
    const now = Date.parse("2026-12-22T10:01:00Z");
    const { agents } = buildRoster(
      [
        event({
          id: "1",
          time: t,
          agent: agent("idle", "Idle bot"),
          activity: "idle",
        }),
        event({
          id: "2",
          time: t,
          agent: agent("active", "Active bot"),
          activity: "running",
        }),
        event({
          id: "3",
          time: t,
          agent: agent("fail", "Fail bot"),
          activity: "failed",
        }),
        event({
          id: "4",
          time: t,
          agent: agent("wait", "Wait bot"),
          activity: "waiting_permission",
        }),
      ],
      now,
    );
    expect(agents.map((a) => a.id)).toEqual(["wait", "fail", "active", "idle"]);
  });

  it("sorts by name then id inside a group", () => {
    const t = "2026-12-22T10:00:00Z";
    const now = Date.parse("2026-12-22T10:01:00Z");
    const { agents } = buildRoster(
      [
        event({
          id: "1",
          time: t,
          agent: agent("b", "Bravo"),
          activity: "idle",
        }),
        event({
          id: "2",
          time: t,
          agent: agent("a", "Alpha"),
          activity: "idle",
        }),
        event({
          id: "3",
          time: t,
          agent: agent("c", "Alpha"),
          activity: "idle",
        }),
      ],
      now,
    );
    expect(agents.map((a) => a.id)).toEqual(["a", "c", "b"]);
  });
});

describe("c93_cap_200_drops_oldest", () => {
  it("drops agents with the oldest lastTime and reports dropped", () => {
    const events = [];
    for (let i = 0; i < 201; i++) {
      const pad = String(i).padStart(3, "0");
      events.push(
        event({
          id: `e${pad}`,
          time: new Date(1_000_000 + i).toISOString(),
          agent: agent(`agent-${pad}`, `Agent ${pad}`),
          activity: "idle",
        }),
      );
    }
    const { agents, dropped } = buildRoster(
      events,
      Date.parse("2026-12-22T12:00:00Z"),
    );
    expect(agents).toHaveLength(200);
    expect(dropped).toBe(1);
    expect(agents.some((a) => a.id === "agent-000")).toBe(false);
  });
});