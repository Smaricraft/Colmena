import { GROUP_ORDER, stateGroup } from "./labels.ts";
import { parseTime } from "./time.ts";
import type {
  OfficeActivity,
  OfficeAgentKind,
  OfficeEvent,
  OfficeStateGroup,
} from "./types.ts";

export type RosterAgent = {
  id: string;
  kind: OfficeAgentKind;
  name: string;
  activity: OfficeActivity;
  group: OfficeStateGroup;
  lastText: string;
  lastTime: number;
  task?: string;
  branch?: string;
  parentId?: string;
  eventCount: number;
  stale: boolean;
};

const STALE_MS = 300_000;
const MAX_AGENTS = 200;

type AgentAccum = {
  id: string;
  kind: OfficeAgentKind;
  name: string;
  activity: OfficeActivity;
  lastText: string;
  lastTime: number;
  task?: string;
  branch?: string;
  parentId?: string;
  eventCount: number;
  latestIndex: number;
};

function compareGroupOrder(a: RosterAgent, b: RosterAgent): number {
  const ga = GROUP_ORDER.indexOf(a.group);
  const gb = GROUP_ORDER.indexOf(b.group);
  if (ga !== gb) {
    return ga - gb;
  }
  const byName = a.name.localeCompare(b.name);
  if (byName !== 0) {
    return byName;
  }
  return a.id.localeCompare(b.id);
}

function compareForDrop(a: RosterAgent, b: RosterAgent): number {
  if (a.lastTime !== b.lastTime) {
    return a.lastTime - b.lastTime;
  }
  return b.id.localeCompare(a.id);
}

export function buildRoster(
  events: readonly OfficeEvent[],
  now: number,
): { agents: RosterAgent[]; dropped: number } {
  const byId = new Map<string, AgentAccum>();

  events.forEach((event, index) => {
    const parsed = parseTime(event.time);
    if (parsed === undefined) {
      return;
    }
    const id = event.agent.id;
    let accum = byId.get(id);
    if (!accum) {
      accum = {
        id,
        kind: event.agent.kind,
        name: event.agent.name,
        activity: event.activity,
        lastText: event.text,
        lastTime: parsed,
        task: event.task,
        branch: event.branch,
        parentId: event.parent_agent,
        eventCount: 0,
        latestIndex: index,
      };
      byId.set(id, accum);
    }
    accum.eventCount += 1;
    const wins =
      parsed > accum.lastTime ||
      (parsed === accum.lastTime && index > accum.latestIndex);
    if (wins) {
      accum.kind = event.agent.kind;
      accum.name = event.agent.name;
      accum.activity = event.activity;
      accum.lastText = event.text;
      accum.lastTime = parsed;
      accum.task = event.task;
      accum.branch = event.branch;
      accum.parentId = event.parent_agent;
      accum.latestIndex = index;
    }
  });

  let agents: RosterAgent[] = [...byId.values()].map((accum) => {
    const group = stateGroup(accum.activity);
    const stale = group === "active" && now - accum.lastTime > STALE_MS;
    return {
      id: accum.id,
      kind: accum.kind,
      name: accum.name,
      activity: accum.activity,
      group,
      lastText: accum.lastText,
      lastTime: accum.lastTime,
      task: accum.task,
      branch: accum.branch,
      parentId: accum.parentId,
      eventCount: accum.eventCount,
      stale,
    };
  });

  let dropped = 0;
  if (agents.length > MAX_AGENTS) {
    const sortedForDrop = [...agents].sort(compareForDrop);
    const toDrop = sortedForDrop.slice(0, agents.length - MAX_AGENTS);
    const dropIds = new Set(toDrop.map((a) => a.id));
    dropped = dropIds.size;
    agents = agents.filter((a) => !dropIds.has(a.id));
  }

  agents.sort(compareGroupOrder);

  return { agents, dropped };
}