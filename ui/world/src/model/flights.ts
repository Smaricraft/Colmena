import { messageColor } from "./labels.ts";
import type { Flight, PlacedAgent, SeenMessage } from "./types.ts";

const FLIGHT_MS = 2500;
const MAX_FLIGHTS = 16;

type FlightCandidate = Flight & { seenAt: number };

function compareKeep(a: FlightCandidate, b: FlightCandidate): number {
  if (a.seenAt !== b.seenAt) {
    return b.seenAt - a.seenAt;
  }
  return b.messageId.localeCompare(a.messageId);
}

function compareSort(a: FlightCandidate, b: FlightCandidate): number {
  if (a.seenAt !== b.seenAt) {
    return a.seenAt - b.seenAt;
  }
  return a.messageId.localeCompare(b.messageId);
}

export function envelopeFlights(
  seen: readonly SeenMessage[],
  agents: readonly PlacedAgent[],
  now: number,
): { flights: Flight[]; dropped: number } {
  const byId = new Map(agents.map((a) => [a.id, a]));
  const candidates: FlightCandidate[] = [];
  let dropped = 0;

  for (const entry of seen) {
    const age = now - entry.seenAt;
    if (age < 0 || age >= FLIGHT_MS) {
      continue;
    }
    const { message } = entry;
    if (message.from === message.to) {
      dropped += 1;
      continue;
    }
    const fromAgent = byId.get(message.from);
    const toAgent = byId.get(message.to);
    if (!fromAgent || !toAgent) {
      dropped += 1;
      continue;
    }

    const progress = age / FLIGHT_MS;
    const from = { x: fromAgent.x, z: fromAgent.z };
    const to = { x: toAgent.x, z: toAgent.z };
    const position = {
      x: from.x + (to.x - from.x) * progress,
      y: 1.5 + 2 * Math.sin(Math.PI * progress),
      z: from.z + (to.z - from.z) * progress,
    };

    candidates.push({
      messageId: message.id,
      kind: message.kind,
      color: messageColor(message.kind),
      progress,
      from,
      to,
      position,
      seenAt: entry.seenAt,
    });
  }

  let working = candidates;
  if (working.length > MAX_FLIGHTS) {
    const sortedForKeep = [...working].sort(compareKeep);
    const keepIds = new Set(
      sortedForKeep.slice(0, MAX_FLIGHTS).map((f) => f.messageId),
    );
    dropped += working.filter((f) => !keepIds.has(f.messageId)).length;
    working = working.filter((f) => keepIds.has(f.messageId));
  }

  working.sort(compareSort);

  const flights: Flight[] = working.map((candidate) => ({
    messageId: candidate.messageId,
    kind: candidate.kind,
    color: candidate.color,
    progress: candidate.progress,
    from: candidate.from,
    to: candidate.to,
    position: candidate.position,
  }));

  return { flights, dropped };
}