import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { OrderTree } from "../src/components/OrderTree.tsx";
import { buildOrderTree, type OrderNode } from "../src/model/orders.ts";
import { message } from "./helpers.ts";

const NOW = Date.parse("2026-12-22T12:00:00Z");

function names(id: string): string {
  const map = new Map<string, string>([
    ["a", "Alpha"],
    ["b", "Beta"],
    ["c", "Gamma"],
  ]);
  return map.get(id) ?? id;
}

function nestedRoots(): OrderNode[] {
  return buildOrderTree(
    [
      message({
        id: "o1",
        time: "2026-12-22T10:00:00Z",
        from: "a",
        to: "b",
        kind: "order",
        text: "Ship the panel",
      }),
      message({
        id: "q1",
        time: "2026-12-22T10:01:00Z",
        from: "b",
        to: "a",
        kind: "question",
        text: "Which file?",
        reply_to: "o1",
      }),
      message({
        id: "n1",
        time: "2026-12-22T10:02:00Z",
        from: "a",
        to: "b",
        kind: "notice",
        text: "Use OrderTree.tsx",
        reply_to: "q1",
      }),
    ],
    NOW,
  ).roots;
}

describe("c123_renders_nested_nodes", () => {
  it("renders a tree of nested nodes with time, names, kind and text", () => {
    render(
      <OrderTree
        roots={nestedRoots()}
        agentName={names}
        onSelectMessage={() => {}}
      />,
    );

    const tree = screen.getByTestId("order-tree");
    expect(tree).toHaveAttribute("role", "tree");

    const nodes = screen.getAllByTestId("order-node");
    expect(nodes).toHaveLength(3);
    expect(nodes[0]).toHaveAttribute("role", "treeitem");
    expect(nodes[0]).toHaveAttribute("data-message-id", "o1");
    expect(nodes[0]).toHaveAttribute("data-kind", "order");
    expect(nodes[0]).toHaveAttribute("aria-expanded", "true");
    expect(nodes[1]).toHaveAttribute("data-message-id", "q1");
    expect(nodes[1]).toHaveAttribute("data-kind", "question");
    expect(nodes[1]).toHaveAttribute("aria-expanded", "true");
    expect(nodes[2]).toHaveAttribute("data-message-id", "n1");
    expect(nodes[2]).toHaveAttribute("data-kind", "notice");
    expect(nodes[2]).not.toHaveAttribute("aria-expanded");

    expect(nodes[1]?.parentElement?.closest("[data-testid='order-node']")).toBe(
      nodes[0],
    );
    expect(nodes[2]?.parentElement?.closest("[data-testid='order-node']")).toBe(
      nodes[1],
    );

    expect(nodes[0]).toHaveTextContent("10:00");
    expect(nodes[0]).toHaveTextContent("Alpha → Beta");
    expect(nodes[0]).toHaveTextContent("Order");
    expect(nodes[0]).toHaveTextContent("Ship the panel");
    expect(nodes[1]).toHaveTextContent("10:01");
    expect(nodes[1]).toHaveTextContent("Beta → Alpha");
    expect(nodes[1]).toHaveTextContent("Question");
    expect(nodes[1]).toHaveTextContent("Which file?");
    expect(nodes[2]).toHaveTextContent("Notice");
    expect(nodes[2]).toHaveTextContent("Use OrderTree.tsx");
  });
});

describe("c123_states_as_text", () => {
  it("shows order and question states as text and none for other kinds", () => {
    const roots = buildOrderTree(
      [
        message({
          id: "open-order",
          time: "2026-12-22T11:50:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "still open",
        }),
        message({
          id: "overdue-order",
          time: "2026-12-22T11:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "too late",
        }),
        message({
          id: "delivered-order",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "done",
        }),
        message({
          id: "delivery",
          time: "2026-12-22T10:05:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          text: "here it is",
          reply_to: "delivered-order",
        }),
        message({
          id: "open-question",
          time: "2026-12-22T11:55:00Z",
          from: "b",
          to: "a",
          kind: "question",
          text: "waiting",
        }),
        message({
          id: "answered-question",
          time: "2026-12-22T11:40:00Z",
          from: "b",
          to: "a",
          kind: "question",
          text: "asked",
        }),
        message({
          id: "answer",
          time: "2026-12-22T11:41:00Z",
          from: "a",
          to: "b",
          kind: "notice",
          text: "reply",
          reply_to: "answered-question",
        }),
      ],
      NOW,
    ).roots;

    render(
      <OrderTree roots={roots} agentName={names} onSelectMessage={() => {}} />,
    );

    const byId = Object.fromEntries(
      screen.getAllByTestId("order-node").map((node) => [
        node.getAttribute("data-message-id"),
        node,
      ]),
    );

    expect(byId["open-order"]).toHaveAttribute("data-state", "open");
    expect(byId["open-order"]).toHaveTextContent("Open");
    expect(byId["overdue-order"]).toHaveAttribute("data-state", "overdue");
    expect(byId["overdue-order"]).toHaveTextContent("Overdue");
    expect(byId["delivered-order"]).toHaveAttribute("data-state", "delivered");
    expect(byId["delivered-order"]).toHaveTextContent("Delivered");
    expect(byId["open-question"]).toHaveAttribute("data-state", "open");
    expect(byId["open-question"]).toHaveTextContent("Open");
    expect(byId["answered-question"]).toHaveAttribute("data-state", "answered");
    expect(byId["answered-question"]).toHaveTextContent("Answered");
    expect(byId["delivery"]).toHaveAttribute("data-state", "none");
    expect(byId["delivery"]).toHaveTextContent("Delivery");
    expect(byId["answer"]).toHaveAttribute("data-state", "none");
    expect(byId["answer"]).not.toHaveTextContent("Open");
    expect(byId["answer"]).not.toHaveTextContent("Answered");
    expect(byId["answer"]).not.toHaveTextContent("Delivered");
    expect(byId["answer"]).not.toHaveTextContent("Overdue");
  });
});

describe("c123_pending_check", () => {
  it("marks a newer delivery with a non-empty criteria union as Pending check", () => {
    const takenAt = Date.parse("2026-12-22T10:30:00Z");
    const roots = buildOrderTree(
      [
        message({
          id: "order-with-criteria",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "with criteria",
          criteria: ["C-01"],
        }),
        message({
          id: "pending-from-order",
          time: "2026-12-22T10:40:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          text: "later delivery",
          reply_to: "order-with-criteria",
          criteria: [],
        }),
        message({
          id: "order-empty",
          time: "2026-12-22T10:10:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "no criteria",
          criteria: [],
        }),
        message({
          id: "no-criteria-delivery",
          time: "2026-12-22T10:45:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          text: "empty union",
          reply_to: "order-empty",
          criteria: [],
        }),
        message({
          id: "judged-delivery",
          time: "2026-12-22T10:20:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          text: "already judged",
          criteria: ["C-02"],
        }),
        message({
          id: "own-criteria-delivery",
          time: "2026-12-22T10:50:00Z",
          from: "b",
          to: "a",
          kind: "delivery",
          text: "own criteria",
          criteria: ["C-03"],
        }),
      ],
      NOW,
    ).roots;

    render(
      <OrderTree
        roots={roots}
        agentName={names}
        lightsTakenAt={takenAt}
        onSelectMessage={() => {}}
      />,
    );

    const byId = Object.fromEntries(
      screen.getAllByTestId("order-node").map((node) => [
        node.getAttribute("data-message-id"),
        node,
      ]),
    );

    function ownText(node: HTMLElement | undefined): string {
      const body = node?.querySelector(".colmena-office-order-node-body");
      return body?.textContent ?? "";
    }

    expect(ownText(byId["pending-from-order"])).toContain("Pending check");
    expect(ownText(byId["own-criteria-delivery"])).toContain("Pending check");
    expect(ownText(byId["no-criteria-delivery"])).not.toContain("Pending check");
    expect(ownText(byId["judged-delivery"])).not.toContain("Pending check");
    expect(ownText(byId["order-with-criteria"])).not.toContain("Pending check");
  });
});

describe("c123_keyboard_navigation", () => {
  it("moves, expands, collapses and keeps one node in the tab order", async () => {
    const user = userEvent.setup();
    render(
      <OrderTree
        roots={nestedRoots()}
        agentName={names}
        onSelectMessage={() => {}}
      />,
    );

    const nodes = () => screen.getAllByTestId("order-node");
    expect(nodes()[0]).toHaveAttribute("tabindex", "0");
    expect(nodes()[1]).toHaveAttribute("tabindex", "-1");
    expect(nodes()[2]).toHaveAttribute("tabindex", "-1");

    nodes()[0]?.focus();
    await user.keyboard("{ArrowDown}");
    expect(nodes()[1]).toHaveFocus();
    expect(nodes()[1]).toHaveAttribute("tabindex", "0");
    expect(nodes()[0]).toHaveAttribute("tabindex", "-1");

    await user.keyboard("{ArrowDown}");
    expect(nodes()[2]).toHaveFocus();

    await user.keyboard("{ArrowLeft}");
    expect(nodes()[1]).toHaveFocus();

    await user.keyboard("{ArrowLeft}");
    expect(nodes()[1]).toHaveAttribute("aria-expanded", "false");
    expect(screen.getAllByTestId("order-node")).toHaveLength(2);

    await user.keyboard("{ArrowRight}");
    expect(nodes()[1]).toHaveAttribute("aria-expanded", "true");
    expect(screen.getAllByTestId("order-node")).toHaveLength(3);

    await user.keyboard("{ArrowRight}");
    expect(nodes()[2]).toHaveFocus();

    await user.keyboard("{ArrowUp}");
    expect(nodes()[1]).toHaveFocus();
  });
});

describe("c123_select_calls_back", () => {
  it("calls onSelectMessage with the focused node on Enter", async () => {
    const user = userEvent.setup();
    const onSelectMessage = vi.fn();
    const roots = nestedRoots();
    render(
      <OrderTree
        roots={roots}
        agentName={names}
        onSelectMessage={onSelectMessage}
      />,
    );

    const nodes = screen.getAllByTestId("order-node");
    nodes[0]?.focus();
    await user.keyboard("{ArrowDown}");
    await user.keyboard("{Enter}");

    expect(onSelectMessage).toHaveBeenCalledTimes(1);
    expect(onSelectMessage.mock.calls[0]?.[0]).toEqual(roots[0]?.children[0]?.message);
  });
});

describe("c123_empty_state", () => {
  it("shows the empty order tree message when there are no roots", () => {
    render(
      <OrderTree roots={[]} agentName={names} onSelectMessage={() => {}} />,
    );

    const empty = screen.getByTestId("order-tree");
    expect(empty).toHaveTextContent(
      "No messages yet. Orders, questions and deliveries between agents appear here.",
    );
    expect(empty).not.toHaveAttribute("role", "tree");
    expect(screen.queryByRole("tree")).not.toBeInTheDocument();
    expect(screen.queryAllByTestId("order-node")).toHaveLength(0);
  });
});

describe("c123_keeps_collapsed_nodes", () => {
  it("keeps a collapsed node collapsed across a new roots array and expands a new parent", async () => {
    const user = userEvent.setup();
    const first = nestedRoots();
    const { rerender } = render(
      <OrderTree roots={first} agentName={names} onSelectMessage={() => {}} />,
    );

    const nodes = () => screen.getAllByTestId("order-node");
    nodes()[0]?.focus();
    await user.keyboard("{ArrowLeft}");
    expect(nodes()[0]).toHaveAttribute("aria-expanded", "false");
    expect(nodes()).toHaveLength(1);

    rerender(
      <OrderTree
        roots={nestedRoots()}
        agentName={names}
        onSelectMessage={() => {}}
      />,
    );
    expect(nodes()[0]).toHaveAttribute("aria-expanded", "false");
    expect(nodes()).toHaveLength(1);

    const withNewParent = buildOrderTree(
      [
        message({
          id: "o1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "Ship the panel",
        }),
        message({
          id: "q1",
          time: "2026-12-22T10:01:00Z",
          from: "b",
          to: "a",
          kind: "question",
          text: "Which file?",
          reply_to: "o1",
        }),
        message({
          id: "n1",
          time: "2026-12-22T10:02:00Z",
          from: "a",
          to: "b",
          kind: "notice",
          text: "Use OrderTree.tsx",
          reply_to: "q1",
        }),
        message({
          id: "o2",
          time: "2026-12-22T10:03:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: "New parent",
        }),
        message({
          id: "q2",
          time: "2026-12-22T10:04:00Z",
          from: "b",
          to: "a",
          kind: "question",
          text: "New child",
          reply_to: "o2",
        }),
      ],
      NOW,
    ).roots;

    rerender(
      <OrderTree
        roots={withNewParent}
        agentName={names}
        onSelectMessage={() => {}}
      />,
    );

    const byId = new Map(
      screen
        .getAllByTestId("order-node")
        .map((node) => [node.getAttribute("data-message-id"), node]),
    );
    expect(byId.get("o1")).toHaveAttribute("aria-expanded", "false");
    expect(byId.get("o2")).toHaveAttribute("aria-expanded", "true");
    expect(byId.get("q2")).toBeDefined();
  });
});

describe("c123_text_is_plain", () => {
  it("renders message text and agent names as plain text without HTML elements", () => {
    const malicious = "<script>alert(1)</script><b>x</b>";
    const roots = buildOrderTree(
      [
        message({
          id: "o1",
          time: "2026-12-22T10:00:00Z",
          from: "a",
          to: "b",
          kind: "order",
          text: malicious,
        }),
      ],
      NOW,
    ).roots;

    const { container } = render(
      <OrderTree
        roots={roots}
        agentName={() => malicious}
        onSelectMessage={() => {}}
      />,
    );

    expect(screen.getByText(malicious)).toBeInTheDocument();
    expect(screen.getByText(`${malicious} → ${malicious}`)).toBeInTheDocument();
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });

  it("renders prototype-like message and agent ids and passes them to callbacks", async () => {
    const user = userEvent.setup();
    const onSelectMessage = vi.fn();
    const roots = buildOrderTree(
      [
        message({
          id: "__proto__",
          time: "2026-12-22T10:00:00Z",
          from: "constructor",
          to: "toString",
          kind: "order",
          text: "plain",
        }),
      ],
      NOW,
    ).roots;

    render(
      <OrderTree
        roots={roots}
        agentName={(id) => id}
        onSelectMessage={onSelectMessage}
      />,
    );

    const node = screen.getByTestId("order-node");
    expect(node).toHaveAttribute("data-message-id", "__proto__");
    expect(node).toHaveTextContent("constructor → toString");
    await user.click(node);
    expect(onSelectMessage).toHaveBeenCalledTimes(1);
    expect(onSelectMessage.mock.calls[0]?.[0]?.id).toBe("__proto__");
    expect(onSelectMessage.mock.calls[0]?.[0]?.from).toBe("constructor");
    expect(onSelectMessage.mock.calls[0]?.[0]?.to).toBe("toString");
  });
});
