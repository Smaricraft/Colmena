import { isOverdue, type OrderNode } from "./orders.ts";

export type SpecLight = "green" | "yellow" | "red" | "grey" | "manual";

export type AlertSettings = {
  overdueMinutes: number;
  loopCount: number;
  loopWindowMinutes: number;
};

export const DEFAULT_ALERT_SETTINGS: AlertSettings = {
  overdueMinutes: 30,
  loopCount: 4,
  loopWindowMinutes: 30,
};

export type AlertPart = string | { agent: string };

export type Alert = {
  id: string;
  kind: "unanswered_order" | "loop" | "delivery_without_proof";
  time: number;
  agents: string[];
  task?: string;
  messageId: string;
  parts: AlertPart[];
};

export type DetectAlertsInput = {
  tree: OrderNode[];
  lights?: { takenAt: number; byCriterion: Record<string, SpecLight> };
  now: number;
  settings: AlertSettings;
};

const MAX_ALERTS = 200;
const LIGHT_RANK: Record<SpecLight, number> = {
  red: 0,
  grey: 1,
  yellow: 2,
  green: 3,
  manual: 4,
};

function compareCodeUnits(a: string, b: string): number {
  if (a < b) {
    return -1;
  }
  if (a > b) {
    return 1;
  }
  return 0;
}

function sortedAgents(from: string, to: string): string[] {
  return [from, to].sort(compareCodeUnits);
}

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function localHm(ms: number): string {
  const date = new Date(ms);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

type FlatNode = {
  node: OrderNode;
  parentId?: string;
};

function flattenTree(tree: readonly OrderNode[]): {
  nodes: FlatNode[];
  byId: Map<string, OrderNode>;
  parentOf: Map<string, string>;
} {
  const nodes: FlatNode[] = [];
  const byId = new Map<string, OrderNode>();
  const parentOf = new Map<string, string>();

  function walk(node: OrderNode, parentId: string | undefined) {
    nodes.push({ node, parentId });
    byId.set(node.message.id, node);
    if (parentId !== undefined) {
      parentOf.set(node.message.id, parentId);
    }
    for (const child of node.children) {
      walk(child, node.message.id);
    }
  }

  for (const root of tree) {
    walk(root, undefined);
  }
  return { nodes, byId, parentOf };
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

export function worstLight(lights: SpecLight[]): SpecLight {
  if (lights.length === 0) {
    return "grey";
  }
  let worst = lights[0] ?? "grey";
  for (const light of lights) {
    if (LIGHT_RANK[light] < LIGHT_RANK[worst]) {
      worst = light;
    }
  }
  return worst;
}

export function alertText(
  alert: Alert,
  agentName: (id: string) => string,
): string {
  return alert.parts
    .map((part) => (typeof part === "string" ? part : agentName(part.agent)))
    .join("");
}

function unansweredAlerts(
  nodes: readonly FlatNode[],
  now: number,
  settings: AlertSettings,
): Alert[] {
  const alerts: Alert[] = [];
  const orderSettings = { overdueMinutes: settings.overdueMinutes };
  for (const { node } of nodes) {
    if (!isOverdue(node, now, orderSettings)) {
      continue;
    }
    const minutes = Math.floor((now - node.time) / 60_000);
    const from = node.message.from;
    const to = node.message.to;
    const alert: Alert = {
      id: `unanswered:${node.message.id}`,
      kind: "unanswered_order",
      time: node.time + settings.overdueMinutes * 60_000,
      agents: sortedAgents(from, to),
      messageId: node.message.id,
      parts: [
        { agent: to },
        " has not delivered the order from ",
        { agent: from },
        ` for ${minutes} minutes.`,
      ],
    };
    if (node.message.task !== undefined) {
      alert.task = node.message.task;
    }
    alerts.push(alert);
  }
  return alerts;
}

function loopAlerts(
  nodes: readonly FlatNode[],
  now: number,
  settings: AlertSettings,
): Alert[] {
  const windowMs = settings.loopWindowMinutes * 60_000;
  const groups = new Map<string, OrderNode[]>();

  for (const { node } of nodes) {
    if (node.message.kind !== "order") {
      continue;
    }
    const task = node.message.task;
    if (task === undefined) {
      continue;
    }
    if (now - node.time > windowMs) {
      continue;
    }
    const from = node.message.from;
    const to = node.message.to;
    if (from === to) {
      continue;
    }
    const [a, b] = sortedAgents(from, to);
    const key = `${a}\0${b}\0${task}`;
    const list = groups.get(key);
    if (list) {
      list.push(node);
    } else {
      groups.set(key, [node]);
    }
  }

  const alerts: Alert[] = [];
  for (const [key, orders] of groups) {
    orders.sort((left, right) => {
      if (left.time !== right.time) {
        return left.time - right.time;
      }
      if (left.message.id < right.message.id) {
        return -1;
      }
      if (left.message.id > right.message.id) {
        return 1;
      }
      return 0;
    });

    let run = 0;
    let previousDir: string | undefined;
    for (const order of orders) {
      const dir = `${order.message.from}\0${order.message.to}`;
      if (previousDir === undefined) {
        run = 1;
      } else if (dir !== previousDir) {
        run += 1;
      }
      previousDir = dir;
    }

    if (run < settings.loopCount) {
      continue;
    }
    const latest = orders[orders.length - 1];
    if (!latest) {
      continue;
    }
    const [a, b, task] = key.split("\0");
    if (a === undefined || b === undefined || task === undefined) {
      continue;
    }
    alerts.push({
      id: `loop:${a}|${b}:${task}`,
      kind: "loop",
      time: latest.time,
      agents: [a, b],
      task,
      messageId: latest.message.id,
      parts: [
        { agent: a },
        " and ",
        { agent: b },
        " have passed task ",
        task,
        " back and forth ",
        String(run),
        " times.",
      ],
    });
  }
  return alerts;
}

function failingCriteria(
  ids: readonly string[],
  byCriterion: Record<string, SpecLight>,
): string[] {
  const failing: string[] = [];
  const seen = new Set<string>();
  for (const id of ids) {
    if (seen.has(id)) {
      continue;
    }
    seen.add(id);
    const light = Object.hasOwn(byCriterion, id) ? byCriterion[id] : undefined;
    if (light !== "green" && light !== "manual") {
      failing.push(id);
    }
  }
  failing.sort(compareCodeUnits);
  return failing;
}

function formatFailingIds(ids: readonly string[]): string {
  if (ids.length <= 10) {
    return ids.join(", ");
  }
  return `${ids.slice(0, 10).join(", ")} and ${ids.length - 10} more`;
}

function proofAlerts(
  nodes: readonly FlatNode[],
  byId: Map<string, OrderNode>,
  parentOf: Map<string, string>,
  lights: DetectAlertsInput["lights"],
): Alert[] {
  if (lights === undefined || !Number.isFinite(lights.takenAt)) {
    return [];
  }

  const alerts: Alert[] = [];
  for (const { node } of nodes) {
    if (node.message.kind !== "delivery") {
      continue;
    }
    const order = nearestOrderAncestor(node, byId, parentOf);
    const union = [
      ...node.message.criteria,
      ...(order?.message.criteria ?? []),
    ];
    if (union.length === 0) {
      continue;
    }
    if (node.time > lights.takenAt) {
      continue;
    }
    const failing = failingCriteria(union, lights.byCriterion);
    if (failing.length === 0) {
      continue;
    }
    const from = node.message.from;
    const to = node.message.to;
    const alert: Alert = {
      id: `proof:${node.message.id}`,
      kind: "delivery_without_proof",
      time: node.time,
      agents: sortedAgents(from, to),
      messageId: node.message.id,
      parts: [
        { agent: from },
        " delivered without proof: ",
        formatFailingIds(failing),
        " not green as of the report at ",
        localHm(lights.takenAt),
        ".",
      ],
    };
    const task = node.message.task ?? order?.message.task;
    if (task !== undefined) {
      alert.task = task;
    }
    alerts.push(alert);
  }
  return alerts;
}

function compareAlerts(a: Alert, b: Alert): number {
  if (a.time !== b.time) {
    return b.time - a.time;
  }
  return compareCodeUnits(a.id, b.id);
}

export function detectAlerts(input: DetectAlertsInput): Alert[] {
  const { tree, lights, now, settings } = input;
  const { nodes, byId, parentOf } = flattenTree(tree);
  const alerts = [
    ...unansweredAlerts(nodes, now, settings),
    ...loopAlerts(nodes, now, settings),
    ...proofAlerts(nodes, byId, parentOf, lights),
  ];
  alerts.sort(compareAlerts);
  return alerts.slice(0, MAX_ALERTS);
}
