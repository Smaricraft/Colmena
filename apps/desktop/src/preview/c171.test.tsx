import "./vitest-world-mock.tsx";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

afterEach(() => {
  cleanup();
});
import { PreviewApp } from "./PreviewApp.tsx";
import { sampleAgentName } from "./sample-office.ts";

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
  it("selects an agent from the roster into AgentPanel", async () => {
    const user = userEvent.setup();
    render(<PreviewApp onExit={() => {}} />);

    const alice = screen
      .getAllByTestId("roster-agent")
      .find((node) => node.getAttribute("data-agent-id") === "alice");
    expect(alice).toBeTruthy();
    await user.click(alice!);

    const header = screen.getByTestId("agent-header");
    expect(within(header).getByText("Alice")).toBeInTheDocument();
  });
});