import { renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { envelopeFlights } from "../src/model/flights.ts";
import { makeSampleWorld } from "../src/sample.ts";
import { useSeenMessages } from "../src/hooks/useSeenMessages.ts";
import { placedAt, worldAgent, worldMessage } from "./helpers.ts";

describe("c105_sample_world_deterministic", () => {
  it("returns the same agents and message for the same inputs", () => {
    const a = makeSampleWorld(5, 12_000);
    const b = makeSampleWorld(5, 12_000);
    expect(a).toEqual(b);
    expect(a.agents).toHaveLength(5);
    expect(a.messages).toHaveLength(1);
  });

  it("clamps n between 1 and 60", () => {
    expect(makeSampleWorld(0, 0).agents).toHaveLength(1);
    expect(makeSampleWorld(100, 0).agents).toHaveLength(60);
  });

  it("treats non-finite n as one agent", () => {
    expect(makeSampleWorld(Number.NaN, 0).agents).toHaveLength(1);
    expect(makeSampleWorld(Number.POSITIVE_INFINITY, 0).agents).toHaveLength(
      1,
    );
  });
});

describe("c105_seen_hook_skips_history", () => {
  it("records messages present on the first render with seenAt zero", () => {
    const messages = [
      worldMessage({ id: "m1", from: "a", to: "b" }),
    ];
    const { result } = renderHook(
      ({ msgs, now }) => useSeenMessages(msgs, now),
      { initialProps: { msgs: messages, now: 5000 } },
    );
    expect(result.current).toEqual([
      { message: messages[0], seenAt: 0 },
    ]);
  });
});

describe("c105_seen_hook_first_sight", () => {
  it("records new messages with the current now", () => {
    const first = [worldMessage({ id: "m1", from: "a", to: "b" })];
    const { result, rerender } = renderHook(
      ({ msgs, now }) => useSeenMessages(msgs, now),
      { initialProps: { msgs: first, now: 1000 } },
    );
    const second = [
      ...first,
      worldMessage({ id: "m2", from: "b", to: "a" }),
    ];
    rerender({ msgs: second, now: 2500 });
    const m2 = result.current.find((s) => s.message.id === "m2");
    expect(m2?.seenAt).toBe(2500);
  });
});

describe("c105_seen_hook_no_replay", () => {
  it("does not record the same message again while it stays in the list", () => {
    const messages = [worldMessage({ id: "m1", from: "a", to: "b" })];
    const { result, rerender } = renderHook(
      ({ msgs, now }) => useSeenMessages(msgs, now),
      { initialProps: { msgs: messages, now: 0 } },
    );
    rerender({ msgs: messages, now: 20_000 });
    expect(result.current).toHaveLength(1);
    expect(result.current[0].seenAt).toBe(0);
  });
});

describe("c105_progress_and_position", () => {
  it("interpolates position along a sine arc", () => {
    const a = worldAgent({ id: "a", task: "t" });
    const b = worldAgent({ id: "b", task: "t" });
    const agents = [
      placedAt(a, 0, 0),
      placedAt(b, 10, 0),
    ];
    const seen = [
      { message: worldMessage({ id: "m", from: "a", to: "b" }), seenAt: 0 },
    ];
  const { flights } = envelopeFlights(seen, agents, 1250);
    expect(flights).toHaveLength(1);
    expect(flights[0].progress).toBeCloseTo(0.5, 5);
    expect(flights[0].position.x).toBeCloseTo(5, 5);
    expect(flights[0].position.y).toBeCloseTo(1.5 + 2, 5);
    expect(flights[0].position.z).toBeCloseTo(0, 5);
  });
});

describe("c105_not_yet_and_finished", () => {
  const a = worldAgent({ id: "a", task: "t" });
  const b = worldAgent({ id: "b", task: "t" });
  const agents = [placedAt(a, 0, 0), placedAt(b, 1, 0)];
  const seen = [
    { message: worldMessage({ id: "m", from: "a", to: "b" }), seenAt: 1000 },
  ];

  it("omits flights before they start", () => {
    expect(envelopeFlights(seen, agents, 500).flights).toHaveLength(0);
  });

  it("omits flights after they finish", () => {
    expect(envelopeFlights(seen, agents, 4000).flights).toHaveLength(0);
  });
});

describe("c105_unknown_or_self_dropped", () => {
  const a = worldAgent({ id: "a", task: "t" });
  const agents = [placedAt(a, 0, 0)];

  it("drops self messages", () => {
    const seen = [
      { message: worldMessage({ id: "m", from: "a", to: "a" }), seenAt: 0 },
    ];
    expect(envelopeFlights(seen, agents, 100).dropped).toBe(1);
  });

  it("drops messages to unknown agents", () => {
    const seen = [
      {
        message: worldMessage({ id: "m", from: "a", to: "missing" }),
        seenAt: 0,
      },
    ];
    expect(envelopeFlights(seen, agents, 100).dropped).toBe(1);
  });
});

describe("c105_cap_16_keeps_latest", () => {
  it("keeps at most sixteen flights with the latest seenAt", () => {
    const agents = [
      placedAt(worldAgent({ id: "a", task: "t" }), 0, 0),
      placedAt(worldAgent({ id: "b", task: "t" }), 1, 0),
    ];
    const seen = [];
    for (let i = 0; i < 20; i++) {
      seen.push({
        message: worldMessage({
          id: `m${String(i).padStart(2, "0")}`,
          from: "a",
          to: "b",
        }),
        seenAt: i * 100,
      });
    }
    const { flights, dropped } = envelopeFlights(seen, agents, 2000);
    expect(flights).toHaveLength(16);
    expect(dropped).toBeGreaterThanOrEqual(4);
    expect(flights[flights.length - 1].messageId).toBe("m19");
  });
});

describe("c105_colors", () => {
  it("maps known kinds to the colour table", () => {
    const agents = [
      placedAt(worldAgent({ id: "a", task: "t" }), 0, 0),
      placedAt(worldAgent({ id: "b", task: "t" }), 1, 0),
    ];
    const kinds = [
      ["order", "#2563eb"],
      ["question", "#eab308"],
      ["delivery", "#16a34a"],
      ["notice", "#6b7280"],
      ["other", "#6b7280"],
    ] as const;

    for (const [kind, color] of kinds) {
      const { flights } = envelopeFlights(
        [
          {
            message: worldMessage({ id: kind, from: "a", to: "b", kind }),
            seenAt: 0,
          },
        ],
        agents,
        500,
      );
      expect(flights[0].color).toBe(color);
    }
  });
});