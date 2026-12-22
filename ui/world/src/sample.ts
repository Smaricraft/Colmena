import { ACTIVITIES, activityLabel } from "./model/labels.ts";
import type { WorldAgent, WorldMessage } from "./model/types.ts";

export function makeSampleWorld(
  n: number,
  now: number,
): { agents: WorldAgent[]; messages: WorldMessage[] } {
  const raw = Number.isFinite(n) ? n : 1;
  const count = Math.min(60, Math.max(1, Math.floor(raw)));
  const agents: WorldAgent[] = [];

  for (let k = 1; k <= count; k++) {
    const activity =
      ACTIVITIES[(Math.floor(now / 4000) + k) % ACTIVITIES.length];
    agents.push({
      id: `sample-${k}`,
      name: `Agent ${k}`,
      kind: "other",
      activity,
      lastText: `Sample ${activityLabel(activity)}`,
      task: `sample-task-${((k - 1) % 6) + 1}`,
    });
  }

  const m = Math.floor(now / 3000);
  const from = `sample-${(m % count) + 1}`;
  const to = `sample-${((m + 1) % count) + 1}`;
  const messages: WorldMessage[] = [
    {
      id: `sample-msg-${m}`,
      time: new Date(m * 3000).toISOString(),
      from,
      to,
      kind: "order",
    },
  ];

  return { agents, messages };
}