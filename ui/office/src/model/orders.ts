import { parseTime } from "./time.ts";
import type { OfficeMessage } from "./types.ts";

export type OrderState = "open" | "answered" | "delivered" | "overdue";

export type OrderNode = {
  message: OfficeMessage;
  time: number;
  state: OrderState | null;
  children: OrderNode[];
};

export type OrderSettings = { overdueMinutes: number };

export const DEFAULT_ORDER_SETTINGS: OrderSettings = { overdueMinutes: 30 };

const MAX_MESSAGES = 2000;
const MAX_DEPTH = 16;

type KeptMessage = {
  message: OfficeMessage;
  time: number;
};

function compareTimeId(
  aTime: number,
  aId: string,
  bTime: number,
  bId: string,
): number {
  if (aTime !== bTime) {
    return aTime - bTime;
  }
  if (aId < bId) {
    return -1;
  }
  if (aId > bId) {
    return 1;
  }
  return 0;
}

function keepMessages(messages: readonly OfficeMessage[]): {
  kept: KeptMessage[];
  dropped: number;
} {
  const parsed: KeptMessage[] = [];
  for (const message of messages) {
    const time = parseTime(message.time);
    if (time === undefined) {
      continue;
    }
    parsed.push({ message, time });
  }

  parsed.sort((a, b) =>
    compareTimeId(a.time, a.message.id, b.time, b.message.id),
  );

  const unique: KeptMessage[] = [];
  const seen = new Set<string>();
  let dropped = 0;
  for (const item of parsed) {
    if (seen.has(item.message.id)) {
      dropped += 1;
      continue;
    }
    seen.add(item.message.id);
    unique.push(item);
  }

  if (unique.length > MAX_MESSAGES) {
    dropped += unique.length - MAX_MESSAGES;
    return { kept: unique.slice(unique.length - MAX_MESSAGES), dropped };
  }
  return { kept: unique, dropped };
}

function depthOf(parentOf: Map<string, string>, id: string): number {
  let depth = 1;
  let current = parentOf.get(id);
  const seen = new Set<string>([id]);
  while (current !== undefined) {
    if (seen.has(current)) {
      break;
    }
    seen.add(current);
    depth += 1;
    current = parentOf.get(current);
  }
  return depth;
}

function createsCycle(
  parentOf: Map<string, string>,
  childId: string,
  parentId: string,
): boolean {
  let current: string | undefined = parentId;
  const seen = new Set<string>();
  while (current !== undefined) {
    if (current === childId) {
      return true;
    }
    if (seen.has(current)) {
      return true;
    }
    seen.add(current);
    current = parentOf.get(current);
  }
  return false;
}

function hasDeliveryDescendant(node: OrderNode): boolean {
  for (const child of node.children) {
    if (child.message.kind === "delivery" || hasDeliveryDescendant(child)) {
      return true;
    }
  }
  return false;
}

export function nearestOrderAncestor(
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

export function isOverdue(
  node: OrderNode,
  now: number,
  settings: OrderSettings,
): boolean {
  if (node.message.kind !== "order") {
    return false;
  }
  if (hasDeliveryDescendant(node)) {
    return false;
  }
  return now - node.time > settings.overdueMinutes * 60_000;
}

function assignState(
  node: OrderNode,
  now: number,
  settings: OrderSettings,
): void {
  for (const child of node.children) {
    assignState(child, now, settings);
  }
  if (node.message.kind === "order") {
    if (hasDeliveryDescendant(node)) {
      node.state = "delivered";
    } else if (isOverdue(node, now, settings)) {
      node.state = "overdue";
    } else {
      node.state = "open";
    }
    return;
  }
  if (node.message.kind === "question") {
    node.state = node.children.length > 0 ? "answered" : "open";
    return;
  }
  node.state = null;
}

function sortLevel(nodes: OrderNode[]): void {
  nodes.sort((a, b) =>
    compareTimeId(a.time, a.message.id, b.time, b.message.id),
  );
  for (const node of nodes) {
    sortLevel(node.children);
  }
}

export function buildOrderTree(
  messages: readonly OfficeMessage[],
  now: number,
  settings: OrderSettings = DEFAULT_ORDER_SETTINGS,
): { roots: OrderNode[]; dropped: number } {
  const { kept, dropped } = keepMessages(messages);
  const keptIds = new Set(kept.map((item) => item.message.id));
  const parentOf = new Map<string, string>();

  for (const item of kept) {
    const replyTo = item.message.reply_to;
    if (replyTo === undefined) {
      continue;
    }
    if (!keptIds.has(replyTo)) {
      continue;
    }
    if (replyTo === item.message.id) {
      continue;
    }
    if (createsCycle(parentOf, item.message.id, replyTo)) {
      continue;
    }
    if (depthOf(parentOf, replyTo) + 1 > MAX_DEPTH) {
      continue;
    }
    parentOf.set(item.message.id, replyTo);
  }

  const nodes = new Map<string, OrderNode>();
  for (const item of kept) {
    nodes.set(item.message.id, {
      message: item.message,
      time: item.time,
      state: null,
      children: [],
    });
  }

  const roots: OrderNode[] = [];
  for (const item of kept) {
    const node = nodes.get(item.message.id);
    if (!node) {
      continue;
    }
    const parentId = parentOf.get(item.message.id);
    if (parentId === undefined) {
      roots.push(node);
      continue;
    }
    const parent = nodes.get(parentId);
    if (!parent) {
      roots.push(node);
      continue;
    }
    parent.children.push(node);
  }

  sortLevel(roots);
  for (const root of roots) {
    assignState(root, now, settings);
  }

  return { roots, dropped };
}
