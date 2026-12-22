import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AgentList } from "../src/components/AgentList.tsx";
import { layoutBuilding } from "../src/model/layout.ts";
import { worldAgent, worldMessage } from "./helpers.ts";

const NOW = Date.parse("2026-12-22T12:00:00Z");

const defaultListProps = {
  messages: [] as const,
  now: NOW,
  onSelect: () => {},
};

describe("c110_empty_state", () => {
  it("shows the empty prompt when there are no agents", () => {
    const layout = layoutBuilding({ projectName: "P", agents: [] });
    render(
      <AgentList {...defaultListProps} layout={layout} agents={[]} />,
    );
    expect(screen.getByTestId("world-agent-list")).toBeInTheDocument();
    expect(
      screen.getByText("No agents yet. Start a task or turn on demo mode."),
    ).toBeInTheDocument();
  });
});

describe("c110_grouped_by_room", () => {
  it("lists agents under their room labels", () => {
    const agents = [
      worldAgent({ id: "b", name: "Bee", task: "task-b" }),
      worldAgent({ id: "a", name: "Aye", task: "task-a" }),
      worldAgent({ id: "l", name: "El" }),
    ];
    const layout = layoutBuilding({ projectName: "P", agents });
    render(
      <AgentList {...defaultListProps} layout={layout} agents={agents} />,
    );

    const lobby = screen.getByRole("heading", { name: "Lobby" });
    expect(within(lobby.parentElement!).getByText("El")).toBeInTheDocument();

    const taskA = screen.getByRole("heading", { name: "task-a" });
    expect(within(taskA.parentElement!).getByText("Aye")).toBeInTheDocument();
  });
});

describe("c110_select_by_click_and_keyboard", () => {
  it("calls onSelect on click, Enter and Space", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const agents = [worldAgent({ id: "one", name: "One", task: "t" })];
    const layout = layoutBuilding({ projectName: "P", agents });

    render(
      <AgentList
        {...defaultListProps}
        layout={layout}
        agents={agents}
        selectedId="one"
        onSelect={onSelect}
      />,
    );

    const button = screen.getByTestId("world-agent");
    expect(button).toHaveAttribute("aria-pressed", "true");

    await user.click(button);
    expect(onSelect).toHaveBeenCalledWith("one");

    onSelect.mockClear();
    button.focus();
    await user.keyboard("{Enter}");
    expect(onSelect).toHaveBeenCalledWith("one");

    onSelect.mockClear();
    await user.keyboard(" ");
    expect(onSelect).toHaveBeenCalledWith("one");
  });
});

describe("c110_lists_unplaced_agents", () => {
  it("lists room overflow agents under their room", () => {
    const agents = [];
    for (let i = 0; i < 13; i++) {
      agents.push(
        worldAgent({
          id: `overflow-${i}`,
          name: `Agent ${i}`,
          task: "crowded",
        }),
      );
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    render(
      <AgentList {...defaultListProps} layout={layout} agents={agents} />,
    );

    const room = screen.getByRole("heading", { name: "crowded" }).parentElement!;
    const buttons = within(room).getAllByTestId("world-agent");
    expect(buttons).toHaveLength(13);
  });

  it('puts agents past the cap and dropped rooms in "Not shown in the world"', () => {
    const agents = [];
    for (let i = 0; i < 201; i++) {
      agents.push(
        worldAgent({
          id: `agent-${i}`,
          name: `Agent ${i}`,
          task: "shared",
        }),
      );
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    render(
      <AgentList {...defaultListProps} layout={layout} agents={agents} />,
    );

    const hidden = screen.getByRole("heading", {
      name: "Not shown in the world",
    }).parentElement!;
    expect(within(hidden).getByText("Agent 200")).toBeInTheDocument();
  });

  it("lists an agent whose task room was dropped from the layout", () => {
    const agents = [];
    for (let i = 0; i < 33; i++) {
      agents.push(
        worldAgent({
          id: `task-agent-${i}`,
          name: `Task agent ${i}`,
          task: `task-${String(i).padStart(2, "0")}`,
        }),
      );
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    expect(layout.droppedRooms).toBe(1);

    render(
      <AgentList {...defaultListProps} layout={layout} agents={agents} />,
    );

    const hidden = screen.getByRole("heading", {
      name: "Not shown in the world",
    }).parentElement!;
    expect(within(hidden).getByText("Task agent 32")).toBeInTheDocument();
  });
});

describe("c110_last_message_line", () => {
  it("shows the latest message when it is less than ten seconds old", () => {
    const agents = [
      worldAgent({ id: "a", name: "Alice", task: "t" }),
      worldAgent({ id: "b", name: "Bob", task: "t" }),
    ];
    const layout = layoutBuilding({ projectName: "P", agents });
    const messages = [
      worldMessage({
        id: "m1",
        from: "a",
        to: "b",
        kind: "order",
        time: new Date(NOW - 5_000).toISOString(),
      }),
    ];

    render(
      <AgentList
        {...defaultListProps}
        layout={layout}
        agents={agents}
        messages={messages}
        now={NOW}
      />,
    );

    expect(screen.getByTestId("world-last-message")).toHaveTextContent(
      "Alice to Bob: order",
    );
  });

  it("hides the line when the latest message is older than ten seconds", () => {
    const agents = [worldAgent({ id: "a", task: "t" })];
    const layout = layoutBuilding({ projectName: "P", agents });
    const messages = [
      worldMessage({
        id: "m1",
        from: "a",
        to: "a",
        time: new Date(NOW - 20_000).toISOString(),
      }),
    ];

    render(
      <AgentList
        {...defaultListProps}
        layout={layout}
        agents={agents}
        messages={messages}
        now={NOW}
      />,
    );

    expect(screen.queryByTestId("world-last-message")).not.toBeInTheDocument();
  });
});

describe("c110_text_is_plain", () => {
  it("renders agent fields as plain text without HTML elements", () => {
    const malicious = '<script>alert(1)</script><b>x</b>';
    const agents = [
      worldAgent({
        id: "x",
        name: malicious,
        task: "t",
        activity: "editing",
        lastText: malicious,
      }),
    ];
    const layout = layoutBuilding({ projectName: "P", agents });

    const { container } = render(
      <AgentList {...defaultListProps} layout={layout} agents={agents} />,
    );

    expect(screen.getByText(malicious)).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});