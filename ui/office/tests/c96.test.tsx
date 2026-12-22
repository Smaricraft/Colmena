import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AgentRoster } from "../src/components/AgentRoster.tsx";
import { rosterAgent } from "./roster-fixtures.ts";

const NOW = Date.parse("2026-12-22T12:00:00Z");

describe("c96_renders_agents_in_order", () => {
  it("lists agents in the given order with labels and metadata", () => {
    const agents = [
      rosterAgent({
        id: "a",
        name: "Alpha",
        kind: "claude_code",
        activity: "editing",
        group: "active",
        lastText: "file.ts",
        lastTime: Date.parse("2026-12-22T11:59:30Z"),
      }),
      rosterAgent({
        id: "b",
        name: "Beta",
        kind: "cursor",
        activity: "idle",
        group: "idle",
        lastText: "done",
        lastTime: Date.parse("2026-12-22T11:00:00Z"),
      }),
    ];

    render(<AgentRoster agents={agents} onSelect={() => {}} now={NOW} />);

    const buttons = screen.getAllByTestId("roster-agent");
    expect(buttons).toHaveLength(2);
    expect(buttons[0]).toHaveAttribute("data-agent-id", "a");
    expect(buttons[1]).toHaveAttribute("data-agent-id", "b");
    expect(buttons[0]).toHaveAttribute("data-activity", "editing");
    expect(buttons[0]).toHaveAttribute("data-stale", "false");

    expect(screen.getByText("Alpha")).toBeInTheDocument();
    expect(screen.getByText("Claude Code")).toBeInTheDocument();
    expect(screen.getByText("Editing")).toBeInTheDocument();
    expect(screen.getByText("file.ts")).toBeInTheDocument();
  });
});

describe("c96_select_by_click_and_keyboard", () => {
  it("calls onSelect when an agent is clicked or activated with Enter or Space", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const agents = [
      rosterAgent({ id: "one", name: "One" }),
      rosterAgent({ id: "two", name: "Two" }),
    ];

    render(<AgentRoster agents={agents} onSelect={onSelect} now={NOW} />);

    const buttons = screen.getAllByTestId("roster-agent");

    await user.click(buttons[0]);
    expect(onSelect).toHaveBeenLastCalledWith("one");

    buttons[1].focus();
    await user.keyboard("{Enter}");
    expect(onSelect).toHaveBeenLastCalledWith("two");

    buttons[1].focus();
    await user.keyboard(" ");
    expect(onSelect).toHaveBeenLastCalledWith("two");
  });
});

describe("c96_selected_is_pressed", () => {
  it("sets aria-pressed on the selected agent only", () => {
    const agents = [
      rosterAgent({ id: "a", name: "A" }),
      rosterAgent({ id: "b", name: "B" }),
    ];

    render(
      <AgentRoster
        agents={agents}
        selectedId="b"
        onSelect={() => {}}
        now={NOW}
      />,
    );

    const buttons = screen.getAllByTestId("roster-agent");
    expect(buttons[0]).toHaveAttribute("aria-pressed", "false");
    expect(buttons[1]).toHaveAttribute("aria-pressed", "true");
  });
});

describe("c96_relative_time", () => {
  it("shows relativeTime for each agent lastTime", () => {
    const agents = [
      rosterAgent({
        id: "a",
        name: "A",
        lastTime: Date.parse("2026-12-22T11:59:40Z"),
      }),
    ];

    render(<AgentRoster agents={agents} onSelect={() => {}} now={NOW} />);

    expect(screen.getByText("20s ago")).toBeInTheDocument();
  });
});

describe("c96_stale_note", () => {
  it("shows quiet minutes beside the activity label when stale", () => {
    const agents = [
      rosterAgent({
        id: "a",
        name: "A",
        activity: "running",
        group: "active",
        stale: true,
        lastTime: Date.parse("2026-12-22T11:52:00Z"),
      }),
    ];

    render(<AgentRoster agents={agents} onSelect={() => {}} now={NOW} />);

    expect(screen.getByText("quiet for 8m")).toBeInTheDocument();
  });
});

describe("c96_empty_state", () => {
  it("shows the empty roster message when there are no agents", () => {
    render(<AgentRoster agents={[]} onSelect={() => {}} now={NOW} />);

    expect(
      screen.getByText(
        "No agents yet. Start a task or turn on demo mode.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryByTestId("agent-roster")).not.toBeInTheDocument();
  });
});

describe("c96_text_is_plain", () => {
  it("renders agent name and lastText as plain text without HTML elements", () => {
    const malicious = '<script>alert(1)</script><b>x</b>';
    const agents = [
      rosterAgent({
        id: "x",
        name: malicious,
        lastText: malicious,
        lastTime: NOW,
      }),
    ];

    const { container } = render(
      <AgentRoster agents={agents} onSelect={() => {}} now={NOW} />,
    );

    expect(screen.getAllByText(malicious)).toHaveLength(2);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});