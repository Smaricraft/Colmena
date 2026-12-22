import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WorldCard } from "../src/components/WorldCard.tsx";
import { worldAgent } from "./helpers.ts";

const baseAgent = worldAgent({
  id: "a1",
  name: "Ada",
  kind: "cursor",
  activity: "editing",
  lastText: "Wrote a test",
  task: "world-card",
  branch: "cursor/world-card",
});

describe("c111_shows_agent_details", () => {
  it("shows name, labels, task, branch, last action and criteria", () => {
    render(
      <WorldCard
        agent={baseAgent}
        criteria={["C-110", "C-111"]}
        onOpenInOffice={() => {}}
        onClose={() => {}}
      />,
    );

    expect(screen.getByTestId("world-card")).toHaveAttribute(
      "role",
      "dialog",
    );
    expect(screen.getByTestId("world-card")).toHaveAttribute(
      "aria-modal",
      "false",
    );
    expect(screen.getByRole("heading", { name: "Ada" })).toBeInTheDocument();
    expect(screen.getByText("Cursor")).toBeInTheDocument();
    expect(screen.getByText("Editing")).toBeInTheDocument();
    expect(screen.getByText("world-card")).toBeInTheDocument();
    expect(screen.getByText("cursor/world-card")).toBeInTheDocument();
    expect(screen.getByText("Wrote a test")).toBeInTheDocument();
    expect(screen.getByText("C-110")).toBeInTheDocument();
  });
});

describe("c111_no_criteria_yet", () => {
  it('shows "No criteria yet." when the criteria list is empty', () => {
    render(
      <WorldCard
        agent={baseAgent}
        criteria={[]}
        onOpenInOffice={() => {}}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText("No criteria yet.")).toBeInTheDocument();
  });
});

describe("c111_open_in_office", () => {
  it("calls onOpenInOffice with the agent id", () => {
    const onOpenInOffice = vi.fn();
    render(
      <WorldCard
        agent={baseAgent}
        criteria={[]}
        onOpenInOffice={onOpenInOffice}
        onClose={() => {}}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Open in office" }));
    expect(onOpenInOffice).toHaveBeenCalledWith("a1");
  });
});

describe("c111_close_and_escape", () => {
  it("calls onClose from the Close button and Escape", () => {
    const onClose = vi.fn();
    render(
      <WorldCard
        agent={baseAgent}
        criteria={[]}
        onOpenInOffice={() => {}}
        onClose={onClose}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);

    onClose.mockClear();
    fireEvent.keyDown(screen.getByTestId("world-card"), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

describe("c111_focus_moves_and_returns", () => {
  it("focuses the heading on open and returns focus to the trigger on close", () => {
    const onClose = vi.fn();
    const Trigger = () => (
      <button type="button" data-testid="trigger">
        Pick agent
      </button>
    );

    const { rerender } = render(
      <>
        <Trigger />
      </>,
    );
    const trigger = screen.getByTestId("trigger");
    trigger.focus();
    expect(trigger).toHaveFocus();

    rerender(
      <>
        <Trigger />
        <WorldCard
          agent={baseAgent}
          criteria={[]}
          onOpenInOffice={() => {}}
          onClose={onClose}
        />
      </>,
    );

    expect(screen.getByRole("heading", { name: "Ada" })).toHaveFocus();

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalled();
    expect(trigger).toHaveFocus();
  });
});

describe("c111_text_is_plain", () => {
  it("renders agent text fields without HTML injection", () => {
    const malicious = '<script>alert(1)</script><b>x</b>';
    const agent = worldAgent({
      id: "x",
      name: malicious,
      lastText: malicious,
      task: malicious,
      branch: malicious,
    });

    const { container } = render(
      <WorldCard
        agent={agent}
        criteria={[malicious]}
        onOpenInOffice={() => {}}
        onClose={() => {}}
      />,
    );

    expect(screen.getAllByText(malicious).length).toBeGreaterThan(0);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});