import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { AgentPanel } from "../src/components/AgentPanel.tsx";
import { event } from "./helpers.ts";
import { rosterAgent } from "./roster-fixtures.ts";

const AGENT = {
  id: "agent-1",
  kind: "claude_code" as const,
  name: "Ada",
};

function panelAgent(
  overrides: Partial<ReturnType<typeof rosterAgent>> = {},
) {
  return rosterAgent({
    name: AGENT.name,
    kind: AGENT.kind,
    ...overrides,
    id: AGENT.id,
  });
}

describe("c99_no_agent", () => {
  it("asks the user to choose an agent when none is selected", () => {
    render(<AgentPanel events={[]} />);

    expect(
      screen.getByText("Choose an agent in the roster or the timeline."),
    ).toBeInTheDocument();
    expect(screen.queryByTestId("agent-header")).not.toBeInTheDocument();
  });
});

describe("c99_header", () => {
  it("shows name, kind, activity, and task and branch when present", () => {
    render(
      <AgentPanel
        agent={panelAgent({
          activity: "editing",
          group: "active",
          task: "T-12",
          branch: "feat/panel",
        })}
        events={[]}
      />,
    );

    const header = screen.getByTestId("agent-header");
    expect(header).toHaveTextContent("Ada");
    expect(header).toHaveTextContent("Claude Code");
    expect(header).toHaveTextContent("Editing");
    expect(header).toHaveTextContent("T-12");
    expect(header).toHaveTextContent("feat/panel");
  });

  it("omits task and branch when they are absent", () => {
    render(
      <AgentPanel
        agent={panelAgent({ activity: "idle", group: "idle" })}
        events={[]}
      />,
    );

    const header = screen.getByTestId("agent-header");
    expect(header).toHaveTextContent("Ada");
    expect(header).not.toHaveTextContent("T-12");
    expect(header).not.toHaveTextContent("feat/panel");
  });
});

describe("c99_history_newest_first_capped", () => {
  it("lists this agent events newest first and keeps at most 200", () => {
    const events = [];
    for (let i = 0; i < 205; i += 1) {
      const minutes = String(Math.floor(i / 60)).padStart(2, "0");
      const seconds = String(i % 60).padStart(2, "0");
      events.push(
        event({
          id: `e-${i}`,
          time: `2026-12-22T10:${minutes}:${seconds}Z`,
          agent: AGENT,
          kind: "note",
          text: `event ${i}`,
        }),
      );
    }
    events.push(
      event({
        id: "other",
        time: "2026-12-22T11:00:00Z",
        agent: { id: "other", kind: "cursor", name: "Other" },
        text: "not this agent",
      }),
    );
    events.reverse();

    render(<AgentPanel agent={panelAgent()} events={events} />);

    const rows = screen.getAllByTestId("activity-row");
    expect(rows).toHaveLength(200);
    expect(rows[0]).toHaveAttribute("data-kind", "note");
    expect(rows[0]).toHaveTextContent("10:03:24");
    expect(rows[0]).toHaveTextContent("event 204");
    expect(rows[199]).toHaveTextContent("10:00:05");
    expect(rows[199]).toHaveTextContent("event 5");
    expect(screen.queryByText("not this agent")).not.toBeInTheDocument();
    expect(screen.queryByText("event 4")).not.toBeInTheDocument();
  });
});

describe("c99_filters", () => {
  it("filters activity rows and marks the active filter with aria-pressed", async () => {
    const user = userEvent.setup();
    const events = [
      event({
        id: "n1",
        time: "2026-12-22T10:00:01Z",
        agent: AGENT,
        kind: "note",
        text: "a note",
      }),
      event({
        id: "t1",
        time: "2026-12-22T10:00:02Z",
        agent: AGENT,
        kind: "tool_started",
        tool: "Read",
        text: "reading",
      }),
      event({
        id: "t2",
        time: "2026-12-22T10:00:03Z",
        agent: AGENT,
        kind: "tool_finished",
        tool: "Read",
        text: "read done",
      }),
      event({
        id: "p1",
        time: "2026-12-22T10:00:04Z",
        agent: AGENT,
        kind: "permission_requested",
        text: "need write",
      }),
      event({
        id: "p2",
        time: "2026-12-22T10:00:05Z",
        agent: AGENT,
        kind: "permission_resolved",
        text: "allowed",
      }),
      event({
        id: "err",
        time: "2026-12-22T10:00:06Z",
        agent: AGENT,
        kind: "error",
        text: "boom",
      }),
      event({
        id: "fail",
        time: "2026-12-22T10:00:07Z",
        agent: AGENT,
        kind: "note",
        activity: "failed",
        text: "failed note",
      }),
    ];

    render(<AgentPanel agent={panelAgent()} events={events} />);

    expect(screen.getByRole("button", { name: "All" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getAllByTestId("activity-row")).toHaveLength(7);

    await user.click(screen.getByRole("button", { name: "Tools" }));
    expect(screen.getByRole("button", { name: "Tools" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByRole("button", { name: "All" })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    const toolRows = screen.getAllByTestId("activity-row");
    expect(toolRows).toHaveLength(2);
    expect(toolRows.map((row) => row.getAttribute("data-kind"))).toEqual([
      "tool_finished",
      "tool_started",
    ]);

    await user.click(screen.getByRole("button", { name: "Permissions" }));
    const permissionRows = screen.getAllByTestId("activity-row");
    expect(permissionRows).toHaveLength(2);
    expect(permissionRows.map((row) => row.getAttribute("data-kind"))).toEqual([
      "permission_resolved",
      "permission_requested",
    ]);

    await user.click(screen.getByRole("button", { name: "Errors" }));
    const errorRows = screen.getAllByTestId("activity-row");
    expect(errorRows).toHaveLength(2);
    expect(errorRows.map((row) => row.textContent)).toEqual([
      expect.stringContaining("failed note"),
      expect.stringContaining("boom"),
    ]);
  });
});

describe("c99_terminal_tab_only_with_slot", () => {
  it("shows the Terminal tab only when a terminal slot is given", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <AgentPanel agent={panelAgent()} events={[]} />,
    );

    expect(screen.getByRole("tab", { name: "Activity" })).toBeInTheDocument();
    expect(
      screen.queryByRole("tab", { name: "Terminal" }),
    ).not.toBeInTheDocument();

    rerender(
      <AgentPanel
        agent={panelAgent()}
        events={[]}
        terminal={<p>pty output</p>}
      />,
    );

    expect(screen.getByRole("tab", { name: "Terminal" })).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Terminal" }));
    expect(screen.getByText("pty output")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "All" })).not.toBeInTheDocument();
  });
});

describe("c99_tabs_keyboard", () => {
  it("moves between tabs with the arrow keys", async () => {
    const user = userEvent.setup();
    render(
      <AgentPanel
        agent={panelAgent()}
        events={[]}
        terminal={<p>pty output</p>}
      />,
    );

    const activity = screen.getByRole("tab", { name: "Activity" });
    const terminal = screen.getByRole("tab", { name: "Terminal" });
    expect(activity).toHaveAttribute("aria-selected", "true");
    expect(terminal).toHaveAttribute("aria-selected", "false");
    expect(screen.getByRole("tablist")).toBeInTheDocument();
    expect(screen.getByRole("tabpanel")).toBeInTheDocument();

    activity.focus();
    await user.keyboard("{ArrowRight}");
    expect(terminal).toHaveAttribute("aria-selected", "true");
    expect(activity).toHaveAttribute("aria-selected", "false");
    expect(screen.getByText("pty output")).toBeInTheDocument();

    await user.keyboard("{ArrowLeft}");
    expect(activity).toHaveAttribute("aria-selected", "true");
    expect(terminal).toHaveAttribute("aria-selected", "false");
    expect(screen.getByRole("button", { name: "All" })).toBeInTheDocument();
  });
});

describe("c99_text_is_plain", () => {
  it("renders event text and tool name as plain text without HTML elements", () => {
    const malicious = "<script>alert(1)</script><b>x</b>";
    const { container } = render(
      <AgentPanel
        agent={panelAgent()}
        events={[
          event({
            id: "x",
            time: "2026-12-22T10:00:00Z",
            agent: AGENT,
            kind: "tool_started",
            tool: malicious,
            text: malicious,
          }),
        ]}
      />,
    );

    expect(screen.getAllByText(malicious)).toHaveLength(2);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});
