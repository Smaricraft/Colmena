import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Timeline } from "../src/components/Timeline.tsx";
import { event, message } from "./helpers.ts";
import { rosterAgent } from "./roster-fixtures.ts";

const START = Date.parse("2026-12-22T12:00:00Z");
const END = Date.parse("2026-12-22T12:15:00Z");

describe("c97_marks_and_arrows", () => {
  it("renders row labels, marks and arrows in the timeline svg", () => {
    const agents = [
      rosterAgent({ id: "a", name: "Alpha" }),
      rosterAgent({ id: "b", name: "Beta" }),
    ];
    const events = [
      event({
        id: "e1",
        time: "2026-12-22T12:05:00Z",
        agent: { id: "a", kind: "cursor", name: "Alpha" },
        activity: "editing",
      }),
    ];
    const messages = [
      message({
        id: "m1",
        time: "2026-12-22T12:06:00Z",
        from: "a",
        to: "b",
        kind: "order",
        text: "go",
      }),
    ];

    render(
      <Timeline
        agents={agents}
        events={events}
        messages={messages}
        start={START}
        end={END}
        onSelectAgent={() => {}}
      />,
    );

    const svg = screen.getByTestId("timeline");
    expect(within(svg).getByText("Alpha")).toBeInTheDocument();
    expect(within(svg).getByText("Beta")).toBeInTheDocument();

    const marks = screen.getAllByTestId("timeline-mark");
    expect(marks).toHaveLength(1);
    expect(marks[0]).toHaveAttribute("data-event-id", "e1");
    expect(marks[0]).toHaveAttribute("data-activity", "editing");
    expect(marks[0]).toHaveAttribute("tabindex", "0");

    const arrows = screen.getAllByTestId("timeline-arrow");
    expect(arrows).toHaveLength(1);
    expect(arrows[0]).toHaveAttribute("data-message-id", "m1");
    expect(arrows[0]).toHaveAttribute("data-kind", "order");

    const axisLabels = within(svg).getAllByText(/^\d{2}:\d{2}$/);
    expect(axisLabels.length).toBeGreaterThanOrEqual(3);
  });
});

describe("c97_kinds_have_dash_patterns", () => {
  it("assigns solid, dashed, thick and dotted strokes per message kind", () => {
    const agents = [
      rosterAgent({ id: "a", name: "A" }),
      rosterAgent({ id: "b", name: "B" }),
    ];
    const kinds = ["order", "question", "delivery", "notice"] as const;
    const messages = kinds.map((kind, i) =>
      message({
        id: `m-${kind}`,
        time: new Date(START + (i + 1) * 60_000).toISOString(),
        from: "a",
        to: "b",
        kind,
        text: kind,
      }),
    );

    render(
      <Timeline
        agents={agents}
        events={[]}
        messages={messages}
        start={START}
        end={END}
        onSelectAgent={() => {}}
      />,
    );

    const order = document.querySelector(
      '[data-testid="timeline-arrow"][data-kind="order"]',
    );
    const question = document.querySelector(
      '[data-testid="timeline-arrow"][data-kind="question"]',
    );
    const delivery = document.querySelector(
      '[data-testid="timeline-arrow"][data-kind="delivery"]',
    );
    const notice = document.querySelector(
      '[data-testid="timeline-arrow"][data-kind="notice"]',
    );

    expect(order?.getAttribute("stroke-dasharray")).toBeNull();
    expect(question?.getAttribute("stroke-dasharray")).toBe("6 4");
    expect(delivery?.getAttribute("stroke-width")).toBe("4");
    expect(notice?.getAttribute("stroke-dasharray")).toBe("2 4");

    expect(order).toHaveClass("colmena-office-timeline-arrow--order");
    expect(order).not.toBeNull();
    expect(question).toHaveClass("colmena-office-timeline-arrow--question");
    expect(delivery).toHaveClass("colmena-office-timeline-arrow--delivery");
    expect(notice).toHaveClass("colmena-office-timeline-arrow--notice");
  });
});

describe("c97_text_alternative", () => {
  it("lists one accessible line per arrow", () => {
    const agents = [
      rosterAgent({ id: "a", name: "Alpha" }),
      rosterAgent({ id: "b", name: "Beta" }),
    ];
    const messages = [
      message({
        id: "m1",
        time: "2026-12-22T12:05:30Z",
        from: "a",
        to: "b",
        kind: "question",
        text: "why?",
      }),
    ];

    render(
      <Timeline
        agents={agents}
        events={[]}
        messages={messages}
        start={START}
        end={END}
        onSelectAgent={() => {}}
      />,
    );

    const list = screen.getByTestId("timeline-text");
    expect(list.tagName).toBe("UL");
    expect(list).toHaveTextContent(
      "12:05, Alpha to Beta, question: why?",
    );
  });
});

describe("c97_dropped_note", () => {
  it("shows a note when layout caps drop marks or arrows", () => {
    const agents = [rosterAgent({ id: "a", name: "A" })];
    const events = [];
    for (let i = 0; i < 502; i++) {
      events.push(
        event({
          id: `e${i}`,
          time: new Date(START + i * 1000).toISOString(),
          agent: { id: "a", kind: "cursor", name: "A" },
        }),
      );
    }

    render(
      <Timeline
        agents={agents}
        events={events}
        messages={[]}
        start={START}
        end={END}
        onSelectAgent={() => {}}
      />,
    );

    expect(
      screen.getByText("Some older items are not shown."),
    ).toBeInTheDocument();
  });
});