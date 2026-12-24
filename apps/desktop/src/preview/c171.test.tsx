import "./vitest-world-mock";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PreviewApp } from "./PreviewApp";
import { sampleAgentName } from "./sample-office";

afterEach(() => {
  cleanup();
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("c171_office_renders_sample", () => {
  it("shows roster, timeline, order tree nesting, and unanswered alert", async () => {
    render(<PreviewApp onExit={() => {}} />);

    const rosterAgents = screen.getAllByTestId("roster-agent");
    expect(rosterAgents).toHaveLength(6);

    expect(screen.getAllByTestId("timeline-mark").length).toBeGreaterThan(0);

    const tree = screen.getByTestId("order-tree");
    const answered = within(tree)
      .getByText(/Ship the preview office tab/i)
      .closest("[data-testid='order-node']") as HTMLElement | null;
    expect(answered).toBeTruthy();
    expect(
      within(answered!).getByText(/Office tab renders with sample data/i),
    ).toBeInTheDocument();

    const alerts = screen.getAllByTestId("alert");
    expect(
      alerts.some((node) =>
        node.textContent?.includes("has not delivered the order"),
      ),
    ).toBe(true);
    expect(
      alerts.some((node) => node.textContent?.includes(sampleAgentName("alice"))),
    ).toBe(true);
  });
});

describe("c171_select_agent_opens_panel", () => {
  it("selects an agent from the roster, timeline, and alerts into AgentPanel", async () => {
    const user = userEvent.setup();
    render(<PreviewApp onExit={() => {}} />);

    const aliceRoster = screen
      .getAllByTestId("roster-agent")
      .find((node) => node.getAttribute("data-agent-id") === "alice");
    expect(aliceRoster).toBeTruthy();
    await user.click(aliceRoster!);
    expect(within(screen.getByTestId("agent-header")).getByText("Alice")).toBeInTheDocument();

    const timeline = screen.getByTestId("timeline");
    const marks = within(timeline).getAllByTestId("timeline-mark");
    const evtForBob = marks.find(
      (node) => node.getAttribute("data-event-id") === "evt-37",
    );
    expect(evtForBob).toBeTruthy();
    await user.click(evtForBob!);
    expect(within(screen.getByTestId("agent-header")).getByText("Bob")).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Go to Alice" }),
    );
    expect(within(screen.getByTestId("agent-header")).getByText("Alice")).toBeInTheDocument();
  });
});