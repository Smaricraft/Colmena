import type { RosterAgent } from "../src/model/roster.ts";

export function rosterAgent(
  overrides: Partial<RosterAgent> & Pick<RosterAgent, "id">,
): RosterAgent {
  return {
    kind: "cursor",
    name: overrides.id,
    activity: "idle",
    group: "idle",
    lastText: "",
    lastTime: 0,
    eventCount: 1,
    stale: false,
    ...overrides,
  };
}