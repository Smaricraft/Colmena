import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import type { OrderNode, OrderState } from "../model/orders.ts";
import type { OfficeMessage, OfficeMessageKind } from "../model/types.ts";
import { formatLocalHHMM } from "./time-format.ts";
import "./OrderTree.css";

export type OrderTreeProps = {
  roots: OrderNode[];
  agentName: (id: string) => string;
  lightsTakenAt?: number;
  onSelectMessage: (message: OfficeMessage) => void;
  selectedMessageId?: string;
};

const EMPTY_TEXT =
  "No messages yet. Orders, questions and deliveries between agents appear here.";

const KIND_LABEL: Record<OfficeMessageKind, string> = {
  order: "Order",
  question: "Question",
  delivery: "Delivery",
  notice: "Notice",
};

const STATE_LABEL: Record<OrderState, string> = {
  open: "Open",
  answered: "Answered",
  delivered: "Delivered",
  overdue: "Overdue",
};

type VisibleNode = {
  node: OrderNode;
  parentId?: string;
};

function collectExpandableIds(nodes: readonly OrderNode[]): string[] {
  const ids: string[] = [];
  function walk(node: OrderNode) {
    if (node.children.length > 0) {
      ids.push(node.message.id);
    }
    for (const child of node.children) {
      walk(child);
    }
  }
  for (const node of nodes) {
    walk(node);
  }
  return ids;
}

function flattenVisible(
  nodes: readonly OrderNode[],
  expanded: ReadonlySet<string>,
  parentId?: string,
): VisibleNode[] {
  const visible: VisibleNode[] = [];
  for (const node of nodes) {
    visible.push({ node, parentId });
    if (node.children.length > 0 && expanded.has(node.message.id)) {
      visible.push(...flattenVisible(node.children, expanded, node.message.id));
    }
  }
  return visible;
}

function indexTree(nodes: readonly OrderNode[]): {
  byId: Map<string, OrderNode>;
  parentOf: Map<string, string>;
} {
  const byId = new Map<string, OrderNode>();
  const parentOf = new Map<string, string>();
  function walk(node: OrderNode, parentId: string | undefined) {
    byId.set(node.message.id, node);
    if (parentId !== undefined) {
      parentOf.set(node.message.id, parentId);
    }
    for (const child of node.children) {
      walk(child, node.message.id);
    }
  }
  for (const node of nodes) {
    walk(node, undefined);
  }
  return { byId, parentOf };
}

function nearestOrderAncestor(
  node: OrderNode,
  byId: Map<string, OrderNode>,
  parentOf: Map<string, string>,
): OrderNode | undefined {
  let current = parentOf.get(node.message.id);
  const seen = new Set<string>();
  while (current !== undefined) {
    if (seen.has(current)) {
      break;
    }
    seen.add(current);
    const parent = byId.get(current);
    if (!parent) {
      break;
    }
    if (parent.message.kind === "order") {
      return parent;
    }
    current = parentOf.get(current);
  }
  return undefined;
}

function criteriaUnion(
  node: OrderNode,
  byId: Map<string, OrderNode>,
  parentOf: Map<string, string>,
): string[] {
  const order = nearestOrderAncestor(node, byId, parentOf);
  return [...node.message.criteria, ...(order?.message.criteria ?? [])];
}

function showsPendingCheck(
  node: OrderNode,
  lightsTakenAt: number | undefined,
  byId: Map<string, OrderNode>,
  parentOf: Map<string, string>,
): boolean {
  if (node.message.kind !== "delivery") {
    return false;
  }
  if (lightsTakenAt === undefined || !Number.isFinite(lightsTakenAt)) {
    return false;
  }
  if (!(node.time > lightsTakenAt)) {
    return false;
  }
  return criteriaUnion(node, byId, parentOf).length > 0;
}

function nodeStateAttr(state: OrderState | null): string {
  return state ?? "none";
}

type OrderTreeItemProps = {
  node: OrderNode;
  agentName: (id: string) => string;
  lightsTakenAt?: number;
  byId: Map<string, OrderNode>;
  parentOf: Map<string, string>;
  expanded: ReadonlySet<string>;
  focusedId: string | undefined;
  selectedMessageId?: string;
  itemRefs: Map<string, HTMLLIElement>;
  onFocusNode: (id: string) => void;
  onSelect: (message: OfficeMessage) => void;
  onKeyDown: (event: KeyboardEvent<HTMLLIElement>, node: OrderNode) => void;
};

function OrderTreeItem({
  node,
  agentName,
  lightsTakenAt,
  byId,
  parentOf,
  expanded,
  focusedId,
  selectedMessageId,
  itemRefs,
  onFocusNode,
  onSelect,
  onKeyDown,
}: OrderTreeItemProps) {
  const id = node.message.id;
  const hasChildren = node.children.length > 0;
  const isExpanded = hasChildren && expanded.has(id);
  const selected = selectedMessageId === id;
  const pending = showsPendingCheck(node, lightsTakenAt, byId, parentOf);
  const fromName = agentName(node.message.from);
  const toName = agentName(node.message.to);

  return (
    <li
      ref={(el) => {
        if (el) {
          itemRefs.set(id, el);
        } else {
          itemRefs.delete(id);
        }
      }}
      className={
        selected
          ? "colmena-office-order-node colmena-office-order-node--selected"
          : "colmena-office-order-node"
      }
      role="treeitem"
      data-testid="order-node"
      data-message-id={id}
      data-kind={node.message.kind}
      data-state={nodeStateAttr(node.state)}
      aria-expanded={hasChildren ? isExpanded : undefined}
      aria-selected={selected}
      tabIndex={focusedId === id ? 0 : -1}
      onFocus={(event) => {
        event.stopPropagation();
        onFocusNode(id);
      }}
      onClick={(event) => {
        event.stopPropagation();
        onFocusNode(id);
        onSelect(node.message);
      }}
      onKeyDown={(event) => onKeyDown(event, node)}
    >
      <div className="colmena-office-order-node-body">
        <span className="colmena-office-order-node-time">
          {formatLocalHHMM(node.time)}
        </span>
        <span className="colmena-office-order-node-parties">
          {fromName} → {toName}
        </span>
        <span className="colmena-office-order-node-kind">
          {KIND_LABEL[node.message.kind]}
        </span>
        {node.state ? (
          <span className="colmena-office-order-node-state">
            {STATE_LABEL[node.state]}
          </span>
        ) : null}
        {pending ? (
          <span className="colmena-office-order-node-pending">Pending check</span>
        ) : null}
        <span className="colmena-office-order-node-text">{node.message.text}</span>
      </div>
      {hasChildren && isExpanded ? (
        <ul className="colmena-office-order-group" role="group">
          {node.children.map((child) => (
            <OrderTreeItem
              key={child.message.id}
              node={child}
              agentName={agentName}
              lightsTakenAt={lightsTakenAt}
              byId={byId}
              parentOf={parentOf}
              expanded={expanded}
              focusedId={focusedId}
              selectedMessageId={selectedMessageId}
              itemRefs={itemRefs}
              onFocusNode={onFocusNode}
              onSelect={onSelect}
              onKeyDown={onKeyDown}
            />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

export function OrderTree({
  roots,
  agentName,
  lightsTakenAt,
  onSelectMessage,
  selectedMessageId,
}: OrderTreeProps) {
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(
    () => new Set(collectExpandableIds(roots)),
  );
  const [focusedId, setFocusedId] = useState<string | undefined>(
    () => roots[0]?.message.id,
  );
  const itemRefs = useRef(new Map<string, HTMLLIElement>()).current;
  const shouldFocus = useRef(false);
  const seenExpandableIds = useRef<Set<string> | null>(null);
  if (seenExpandableIds.current === null) {
    seenExpandableIds.current = new Set(collectExpandableIds(roots));
  }

  useEffect(() => {
    const seen = seenExpandableIds.current;
    if (seen === null) {
      return;
    }
    const newlyExpandable: string[] = [];
    for (const id of collectExpandableIds(roots)) {
      if (!seen.has(id)) {
        seen.add(id);
        newlyExpandable.push(id);
      }
    }
    if (newlyExpandable.length === 0) {
      return;
    }
    setExpanded((prev) => {
      const next = new Set(prev);
      for (const id of newlyExpandable) {
        next.add(id);
      }
      return next;
    });
  }, [roots]);

  const { byId, parentOf } = useMemo(() => indexTree(roots), [roots]);
  const visible = useMemo(
    () => flattenVisible(roots, expanded),
    [roots, expanded],
  );

  useEffect(() => {
    if (visible.length === 0) {
      setFocusedId(undefined);
      return;
    }
    const stillVisible = visible.some((item) => item.node.message.id === focusedId);
    if (!stillVisible) {
      setFocusedId(visible[0]?.node.message.id);
    }
  }, [focusedId, visible]);

  useEffect(() => {
    if (!shouldFocus.current || focusedId === undefined) {
      return;
    }
    shouldFocus.current = false;
    itemRefs.get(focusedId)?.focus();
  }, [focusedId, itemRefs, visible]);

  function moveFocus(id: string) {
    shouldFocus.current = true;
    setFocusedId(id);
  }

  function handleKeyDown(
    event: KeyboardEvent<HTMLLIElement>,
    node: OrderNode,
  ) {
    const id = node.message.id;
    const index = visible.findIndex((item) => item.node.message.id === id);
    if (index < 0) {
      return;
    }

    if (event.key === "ArrowDown") {
      event.preventDefault();
      event.stopPropagation();
      const next = visible[index + 1];
      if (next) {
        moveFocus(next.node.message.id);
      }
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      event.stopPropagation();
      const prev = visible[index - 1];
      if (prev) {
        moveFocus(prev.node.message.id);
      }
      return;
    }

    if (event.key === "ArrowRight") {
      event.preventDefault();
      event.stopPropagation();
      if (node.children.length === 0) {
        return;
      }
      if (!expanded.has(id)) {
        setExpanded((prev) => new Set(prev).add(id));
        return;
      }
      const firstChild = node.children[0];
      if (firstChild) {
        moveFocus(firstChild.message.id);
      }
      return;
    }

    if (event.key === "ArrowLeft") {
      event.preventDefault();
      event.stopPropagation();
      if (node.children.length > 0 && expanded.has(id)) {
        setExpanded((prev) => {
          const next = new Set(prev);
          next.delete(id);
          return next;
        });
        return;
      }
      const parentId = visible[index]?.parentId;
      if (parentId) {
        moveFocus(parentId);
      }
      return;
    }

    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      onSelectMessage(node.message);
    }
  }

  if (roots.length === 0) {
    return (
      <div className="colmena-office-order-tree-wrap" data-testid="order-tree">
        <p className="colmena-office-order-tree-empty">{EMPTY_TEXT}</p>
      </div>
    );
  }

  const activeId =
    focusedId ?? selectedMessageId ?? roots[0]?.message.id;

  return (
    <ul
      className="colmena-office-order-tree"
      data-testid="order-tree"
      role="tree"
    >
      {roots.map((root) => (
        <OrderTreeItem
          key={root.message.id}
          node={root}
          agentName={agentName}
          lightsTakenAt={lightsTakenAt}
          byId={byId}
          parentOf={parentOf}
          expanded={expanded}
          focusedId={activeId}
          selectedMessageId={selectedMessageId}
          itemRefs={itemRefs}
          onFocusNode={setFocusedId}
          onSelect={onSelectMessage}
          onKeyDown={handleKeyDown}
        />
      ))}
    </ul>
  );
}
