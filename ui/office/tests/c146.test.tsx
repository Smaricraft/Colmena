import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { AgentPanel } from "../src/components/AgentPanel.tsx";
import { rosterAgent } from "./roster-fixtures.ts";

const agent = rosterAgent({ id: "a1", name: "Ada" });

describe("c146_tab_order", () => {
  it("orders tabs Activity, Chat, Terminal, Diff when all slots are given", async () => {
    const user = userEvent.setup();
    render(
      <AgentPanel
        agent={agent}
        events={[]}
        chat={<p>chat slot</p>}
        terminal={<p>terminal slot</p>}
        diff={<p>diff slot</p>}
      />,
    );

    const tabs = screen.getAllByRole("tab").map((tab) => tab.textContent);
    expect(tabs).toEqual(["Activity", "Chat", "Terminal", "Diff"]);

    await user.click(screen.getByRole("tab", { name: "Chat" }));
    expect(screen.getByText("chat slot")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Diff" }));
    expect(screen.getByText("diff slot")).toBeInTheDocument();
  });
});

describe("c146_tabs_only_with_slots", () => {
  it("shows Chat and Diff tabs only when their slots are provided", () => {
    const { rerender } = render(<AgentPanel agent={agent} events={[]} />);
    expect(screen.queryByRole("tab", { name: "Chat" })).not.toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Diff" })).not.toBeInTheDocument();

    rerender(
      <AgentPanel
        agent={agent}
        events={[]}
        chat={<span>chat</span>}
        diff={<span>diff</span>}
      />,
    );
    expect(screen.getByRole("tab", { name: "Chat" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Diff" })).toBeInTheDocument();
    expect(
      screen.queryByRole("tab", { name: "Terminal" }),
    ).not.toBeInTheDocument();
  });
});