import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { OfficeShell } from "../src/components/OfficeShell.tsx";

describe("c95_four_panels", () => {
  it("renders four labelled sections with the expected test ids", () => {
    render(
      <OfficeShell
        tasks={<p>Tasks content</p>}
        agent={<p>Agent content</p>}
        communications={<p>Comms content</p>}
        spec={<p>Spec content</p>}
      />,
    );

    expect(screen.getByRole("heading", { name: "Tasks" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Agent" })).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Communications" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Spec" })).toBeInTheDocument();

    const tasksPanel = screen.getByTestId("office-panel-tasks");
    const agentPanel = screen.getByTestId("office-panel-agent");
    const commsPanel = screen.getByTestId("office-panel-communications");
    const specPanel = screen.getByTestId("office-panel-spec");

    expect(tasksPanel).toHaveAttribute(
      "aria-labelledby",
      "colmena-office-heading-tasks",
    );
    expect(agentPanel).toHaveAttribute(
      "aria-labelledby",
      "colmena-office-heading-agent",
    );
    expect(commsPanel).toHaveAttribute(
      "aria-labelledby",
      "colmena-office-heading-communications",
    );
    expect(specPanel).toHaveAttribute(
      "aria-labelledby",
      "colmena-office-heading-spec",
    );

    expect(tasksPanel).toHaveTextContent("Tasks content");
    expect(agentPanel).toHaveTextContent("Agent content");
    expect(commsPanel).toHaveTextContent("Comms content");
    expect(specPanel).toHaveTextContent("Spec content");
  });
});

describe("c95_empty_panel_placeholder", () => {
  it('shows "Nothing here yet." when a panel slot is empty', () => {
    render(<OfficeShell agent={<span>Busy</span>} />);

    expect(screen.getAllByText("Nothing here yet.")).toHaveLength(3);
    expect(screen.getByTestId("office-panel-agent")).toHaveTextContent("Busy");
  });
});