import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { AlertBadge } from "../src/components/AlertBadge.tsx";
import { AlertsPanel } from "../src/components/AlertsPanel.tsx";
import { alertText, type Alert } from "../src/model/alerts.ts";

function names(id: string): string {
  const map = new Map<string, string>([
    ["a", "Alpha"],
    ["b", "Beta"],
  ]);
  return map.get(id) ?? id;
}

function sampleAlerts(): Alert[] {
  return [
    {
      id: "unanswered:o1",
      kind: "unanswered_order",
      time: Date.parse("2026-12-22T10:30:00Z"),
      agents: ["a", "b"],
      messageId: "o1",
      parts: [
        { agent: "b" },
        " has not delivered the order from ",
        { agent: "a" },
        " for 31 minutes.",
      ],
    },
    {
      id: "loop:a|b:task-1",
      kind: "loop",
      time: Date.parse("2026-12-22T11:00:00Z"),
      agents: ["a", "b"],
      task: "task-1",
      messageId: "o2",
      parts: [
        { agent: "a" },
        " and ",
        { agent: "b" },
        " have passed task ",
        "task-1",
        " back and forth ",
        "4",
        " times.",
      ],
    },
    {
      id: "proof:d1",
      kind: "delivery_without_proof",
      time: Date.parse("2026-12-22T11:15:00Z"),
      agents: ["b", "a"],
      messageId: "d1",
      parts: [
        { agent: "b" },
        " delivered without proof: C-01 not green as of the report at 10:00.",
      ],
    },
  ];
}

describe("c124_alert_rows", () => {
  it("lists each alert with kind label, local time and identity attributes", () => {
    render(
      <AlertsPanel
        alerts={sampleAlerts()}
        agentName={names}
        onSelectAgent={() => {}}
        onSelectMessage={() => {}}
        onDismiss={() => {}}
      />,
    );

    expect(screen.getByTestId("alerts-panel")).toBeInTheDocument();
    const rows = screen.getAllByTestId("alert");
    expect(rows).toHaveLength(3);
    expect(rows[0]).toHaveAttribute("data-alert-id", "unanswered:o1");
    expect(rows[0]).toHaveAttribute("data-kind", "unanswered_order");
    expect(rows[0]).toHaveTextContent("Unanswered order");
    expect(rows[0]).toHaveTextContent("10:30");
    expect(rows[1]).toHaveAttribute("data-kind", "loop");
    expect(rows[1]).toHaveTextContent("Loop");
    expect(rows[1]).toHaveTextContent("11:00");
    expect(rows[2]).toHaveAttribute("data-kind", "delivery_without_proof");
    expect(rows[2]).toHaveTextContent("Delivery without proof");
    expect(rows[2]).toHaveTextContent("11:15");
  });
});

describe("c124_uses_alert_text", () => {
  it("shows alertText for each alert using agentName", () => {
    const alerts = sampleAlerts();
    render(
      <AlertsPanel
        alerts={alerts}
        agentName={names}
        onSelectAgent={() => {}}
        onSelectMessage={() => {}}
        onDismiss={() => {}}
      />,
    );

    for (const alert of alerts) {
      expect(screen.getByText(alertText(alert, names))).toBeInTheDocument();
    }
  });
});

describe("c124_buttons_call_back", () => {
  it("calls agent, message and dismiss callbacks from the alert buttons", async () => {
    const user = userEvent.setup();
    const onSelectAgent = vi.fn();
    const onSelectMessage = vi.fn();
    const onDismiss = vi.fn();
    render(
      <AlertsPanel
        alerts={sampleAlerts().slice(0, 1)}
        agentName={names}
        onSelectAgent={onSelectAgent}
        onSelectMessage={onSelectMessage}
        onDismiss={onDismiss}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Go to Alpha" }));
    expect(onSelectAgent).toHaveBeenCalledWith("a");
    await user.click(screen.getByRole("button", { name: "Go to Beta" }));
    expect(onSelectAgent).toHaveBeenCalledWith("b");
    await user.click(screen.getByRole("button", { name: "Show message" }));
    expect(onSelectMessage).toHaveBeenCalledWith("o1");
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(onDismiss).toHaveBeenCalledWith("unanswered:o1");
  });
});

describe("c124_proof_disabled_note", () => {
  it("shows proofDisabledReason at the top when it is set", () => {
    render(
      <AlertsPanel
        alerts={[]}
        agentName={names}
        onSelectAgent={() => {}}
        onSelectMessage={() => {}}
        onDismiss={() => {}}
        proofDisabledReason="Load a spec report in the Spec panel to check deliveries."
      />,
    );

    expect(
      screen.getByText(
        "Load a spec report in the Spec panel to check deliveries.",
      ),
    ).toBeInTheDocument();
  });
});

describe("c124_empty_state", () => {
  it("shows the empty alerts message when there are no alerts", () => {
    render(
      <AlertsPanel
        alerts={[]}
        agentName={names}
        onSelectAgent={() => {}}
        onSelectMessage={() => {}}
        onDismiss={() => {}}
      />,
    );

    expect(
      screen.getByText(
        "No alerts. Colmena warns you here when an order waits too long, two agents loop, or work is delivered without proof.",
      ),
    ).toBeInTheDocument();
    expect(screen.queryAllByTestId("alert")).toHaveLength(0);
  });
});

describe("c124_badge", () => {
  it("shows Alerts with the count, and hides the count when it is 0", async () => {
    const user = userEvent.setup();
    const onClick = vi.fn();
    const { rerender } = render(<AlertBadge count={3} onClick={onClick} />);

    const badge = screen.getByTestId("alert-badge");
    expect(badge.tagName).toBe("BUTTON");
    expect(badge).toHaveTextContent("Alerts");
    expect(badge).toHaveTextContent("3");
    expect(badge).toHaveAttribute("aria-label", "3 alerts");

    await user.click(badge);
    expect(onClick).toHaveBeenCalledTimes(1);

    rerender(<AlertBadge count={0} onClick={onClick} />);
    const empty = screen.getByTestId("alert-badge");
    expect(empty).toHaveTextContent("Alerts");
    expect(empty).not.toHaveTextContent("0");
    expect(empty).toHaveAttribute("aria-label", "0 alerts");
  });
});

describe("c124_text_is_plain", () => {
  it("renders alert text and agent names as plain text without HTML elements", () => {
    const malicious = "<script>alert(1)</script><b>x</b>";
    const alerts: Alert[] = [
      {
        id: "unanswered:o1",
        kind: "unanswered_order",
        time: Date.parse("2026-12-22T10:30:00Z"),
        agents: ["a"],
        messageId: "o1",
        parts: [{ agent: "a" }, " ", malicious],
      },
    ];

    const { container } = render(
      <AlertsPanel
        alerts={alerts}
        agentName={() => malicious}
        onSelectAgent={() => {}}
        onSelectMessage={() => {}}
        onDismiss={() => {}}
        proofDisabledReason={malicious}
      />,
    );

    expect(screen.getByText(`${malicious} ${malicious}`)).toBeInTheDocument();
    expect(screen.getByText(`Go to ${malicious}`)).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });

  it("renders prototype-like alert and agent ids and passes them to callbacks", async () => {
    const user = userEvent.setup();
    const onSelectAgent = vi.fn();
    const onSelectMessage = vi.fn();
    const onDismiss = vi.fn();
    const alerts: Alert[] = [
      {
        id: "__proto__",
        kind: "unanswered_order",
        time: Date.parse("2026-12-22T10:30:00Z"),
        agents: ["constructor", "constructor"],
        messageId: "toString",
        parts: [{ agent: "constructor" }, " waits"],
      },
    ];

    render(
      <AlertsPanel
        alerts={alerts}
        agentName={(id) => id}
        onSelectAgent={onSelectAgent}
        onSelectMessage={onSelectMessage}
        onDismiss={onDismiss}
      />,
    );

    const row = screen.getByTestId("alert");
    expect(row).toHaveAttribute("data-alert-id", "__proto__");
    expect(screen.getByText("constructor waits")).toBeInTheDocument();
    const goButtons = screen.getAllByRole("button", { name: "Go to constructor" });
    expect(goButtons).toHaveLength(2);
    await user.click(goButtons[0]!);
    expect(onSelectAgent).toHaveBeenCalledWith("constructor");
    await user.click(screen.getByRole("button", { name: "Show message" }));
    expect(onSelectMessage).toHaveBeenCalledWith("toString");
    await user.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(onDismiss).toHaveBeenCalledWith("__proto__");
  });
});
