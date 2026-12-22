import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Timeline } from "../src/components/Timeline.tsx";
import { TimelinePanel } from "../src/components/TimelinePanel.tsx";
import { event } from "./helpers.ts";
import { rosterAgent } from "./roster-fixtures.ts";

const T0 = Date.parse("2026-12-22T12:00:00Z");
const START = T0;
const END = T0 + 15 * 60_000;

describe("c98_window_buttons", () => {
  it("defaults to 15 min pressed and switches window preset on click", () => {
    render(
      <TimelinePanel
        agents={[]}
        events={[]}
        messages={[]}
        onSelectAgent={() => {}}
      />,
    );

    const fifteen = screen.getByRole("button", { name: "15 min" });
    const five = screen.getByRole("button", { name: "5 min" });
    expect(fifteen).toHaveAttribute("aria-pressed", "true");
    expect(five).toHaveAttribute("aria-pressed", "false");

    fireEvent.click(five);
    expect(five).toHaveAttribute("aria-pressed", "true");
    expect(fifteen).toHaveAttribute("aria-pressed", "false");
  });
});

describe("c98_live_follows_time", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(T0);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("advances the visible window end while Live is on", () => {
    render(
      <TimelinePanel
        agents={[]}
        events={[]}
        messages={[]}
        onSelectAgent={() => {}}
      />,
    );

    const svg = screen.getByTestId("timeline");
    const labelsBefore = within(svg)
      .getAllByText(/^\d{2}:\d{2}$/)
      .map((node) => node.textContent);

    act(() => {
      vi.advanceTimersByTime(90_000);
    });

    const labelsAfter = within(svg)
      .getAllByText(/^\d{2}:\d{2}$/)
      .map((node) => node.textContent);
    expect(labelsAfter).not.toEqual(labelsBefore);
  });
});

describe("c98_pause_freezes", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(T0);
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("stops moving the window when Live is turned off", () => {
    render(
      <TimelinePanel
        agents={[]}
        events={[]}
        messages={[]}
        onSelectAgent={() => {}}
      />,
    );

    act(() => {
      vi.advanceTimersByTime(2000);
    });
    const live = screen.getByRole("button", { name: "Live" });
    fireEvent.click(live);
    expect(live).toHaveAttribute("aria-pressed", "false");

    const svg = screen.getByTestId("timeline");
    const frozen = within(svg)
      .getAllByText(/^\d{2}:\d{2}$/)
      .map((node) => node.textContent);
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    const after = within(svg)
      .getAllByText(/^\d{2}:\d{2}$/)
      .map((node) => node.textContent);
    expect(after).toEqual(frozen);
  });
});

describe("c98_tooltip_on_focus", () => {
  it("shows and hides the tooltip on hover and keyboard focus", async () => {
    const user = userEvent.setup();
    const agents = [rosterAgent({ id: "a", name: "Alpha" })];
    const events = [
      event({
        id: "e1",
        time: "2026-12-22T12:05:00Z",
        agent: { id: "a", kind: "cursor", name: "Alpha" },
        activity: "running",
        tool: "pnpm test",
        text: "running tests",
      }),
    ];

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

    const mark = screen.getByTestId("timeline-mark");

    await user.hover(mark);
    let tooltip = screen.getByTestId("timeline-tooltip");
    expect(tooltip).toHaveAttribute("role", "tooltip");
    expect(tooltip).toHaveTextContent("Running a command");
    expect(tooltip).toHaveTextContent("pnpm test");
    expect(tooltip).toHaveTextContent("12:05:00");
    expect(tooltip).toHaveTextContent("running tests");

    await user.unhover(mark);
    expect(screen.queryByTestId("timeline-tooltip")).toBeNull();

    await user.tab();
    expect(mark).toHaveFocus();
    tooltip = screen.getByTestId("timeline-tooltip");
    expect(tooltip).toBeInTheDocument();

    await user.tab();
    expect(mark).not.toHaveFocus();
    expect(screen.queryByTestId("timeline-tooltip")).toBeNull();
  });
});

describe("c98_click_selects_agent", () => {
  it("calls onSelectAgent when a mark is clicked or activated with Enter", async () => {
    const user = userEvent.setup();
    const onSelectAgent = vi.fn();
    const agents = [rosterAgent({ id: "agent-1", name: "One" })];
    const events = [
      event({
        id: "e1",
        time: "2026-12-22T12:05:00Z",
        agent: { id: "agent-1", kind: "cursor", name: "One" },
      }),
    ];

    render(
      <Timeline
        agents={agents}
        events={events}
        messages={[]}
        start={START}
        end={END}
        onSelectAgent={onSelectAgent}
      />,
    );

    await user.click(screen.getByTestId("timeline-mark"));
    expect(onSelectAgent).toHaveBeenCalledWith("agent-1");

    const mark = screen.getByTestId("timeline-mark");
    mark.focus();
    await user.keyboard("{Enter}");
    expect(onSelectAgent).toHaveBeenCalledTimes(2);
  });
});