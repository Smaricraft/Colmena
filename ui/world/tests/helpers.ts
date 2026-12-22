import type { PlacedAgent, WorldAgent, WorldMessage } from "../src/model/types.ts";

export function worldAgent(
  overrides: Partial<WorldAgent> & Pick<WorldAgent, "id">,
): WorldAgent {
  return {
    kind: "cursor",
    name: overrides.id,
    activity: "idle",
    lastText: "",
    ...overrides,
  };
}

export function placedAt(
  agent: WorldAgent,
  x: number,
  z: number,
): PlacedAgent {
  return {
    id: agent.id,
    roomId: agent.task && agent.task.length > 0 ? agent.task : "",
    x,
    z,
    posture: "standing",
    marker: null,
    agent,
  };
}

export function worldMessage(
  overrides: Partial<WorldMessage> & Pick<WorldMessage, "id" | "from" | "to">,
): WorldMessage {
  return {
    time: "2026-12-22T12:00:00Z",
    kind: "order",
    ...overrides,
  };
}