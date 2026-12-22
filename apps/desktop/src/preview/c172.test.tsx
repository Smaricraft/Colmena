import "./vitest-world-mock.tsx";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

afterEach(() => {
  cleanup();
});
import { PreviewApp } from "./PreviewApp.tsx";
import { SAMPLE_FIRST_AGENT_ID } from "./sample-office.ts";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

describe("c172_world_tab_lazy", () => {
  it("renders WorldView only after the 3D world tab is chosen", async () => {
    const user = userEvent.setup();
    render(<PreviewApp onExit={() => {}} />);

    expect(screen.queryByTestId("mock-world-view")).not.toBeInTheDocument();
    const tablist = screen.getByRole("tablist");
    await user.click(within(tablist).getByRole("tab", { name: "3D world" }));
    expect(await screen.findByTestId("mock-world-view")).toBeInTheDocument();
  });
});

describe("c172_open_in_office_switches_tab", () => {
  it("switches to Office and selects the first sample agent", async () => {
    const user = userEvent.setup();
    render(<PreviewApp onExit={() => {}} />);

    const tablist = screen.getByRole("tablist");
    await user.click(within(tablist).getByRole("tab", { name: "3D world" }));
    await user.click(await screen.findByRole("button", { name: "Open in office" }));

    const officeTab = within(tablist).getByRole("tab", { name: "Office" });
    expect(officeTab).toHaveAttribute("aria-selected", "true");

    const selected = screen
      .getAllByTestId("roster-agent")
      .find(
        (node) => node.getAttribute("data-agent-id") === SAMPLE_FIRST_AGENT_ID,
      );
    expect(selected).toHaveAttribute("aria-pressed", "true");
  });
});