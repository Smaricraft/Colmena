import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AgentPanel } from "../src/components/AgentPanel.tsx";
import { rosterAgent } from "./roster-fixtures.ts";

describe("c100_banner_when_waiting", () => {
  it("shows a status banner when the agent is waiting for permission", () => {
    render(
      <AgentPanel
        agent={rosterAgent({
          id: "a",
          name: "Ada",
          activity: "waiting_permission",
          group: "waiting",
        })}
        events={[]}
      />,
    );

    const banner = screen.getByTestId("permission-banner");
    expect(banner).toHaveAttribute("role", "status");
    expect(banner).toHaveTextContent(
      "This agent is waiting for your permission.",
    );
  });

  it("hides the banner when the agent is not waiting", () => {
    render(
      <AgentPanel
        agent={rosterAgent({
          id: "a",
          name: "Ada",
          activity: "editing",
          group: "active",
        })}
        events={[]}
      />,
    );

    expect(screen.queryByTestId("permission-banner")).not.toBeInTheDocument();
  });
});

describe("c100_answer_button_only_with_callback", () => {
  it("shows Answer only when onOpenPermission is given", async () => {
    const user = userEvent.setup();
    const onOpenPermission = vi.fn();
    const waiting = rosterAgent({
      id: "a",
      name: "Ada",
      activity: "waiting_permission",
      group: "waiting",
    });

    const { rerender } = render(
      <AgentPanel agent={waiting} events={[]} />,
    );

    expect(
      screen.queryByRole("button", { name: "Answer" }),
    ).not.toBeInTheDocument();

    rerender(
      <AgentPanel
        agent={waiting}
        events={[]}
        onOpenPermission={onOpenPermission}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Answer" }));
    expect(onOpenPermission).toHaveBeenCalledTimes(1);
  });
});
