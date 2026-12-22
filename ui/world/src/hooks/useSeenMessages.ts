import { useRef } from "react";
import type { SeenMessage, WorldMessage } from "../model/types.ts";

const MAX_SEEN = 1000;

export function useSeenMessages(
  messages: readonly WorldMessage[],
  now: number,
): SeenMessage[] {
  const mapRef = useRef<Map<string, number>>(new Map());
  const firstRef = useRef(true);

  const currentIds = new Set(messages.map((m) => m.id));
  const map = mapRef.current;

  if (firstRef.current) {
    firstRef.current = false;
    for (const message of messages) {
      map.set(message.id, 0);
    }
  } else {
    for (const message of messages) {
      if (!map.has(message.id)) {
        while (map.size >= MAX_SEEN) {
          let oldestId: string | undefined;
          let oldestAt = Infinity;
          for (const [id, seenAt] of map) {
            if (seenAt < oldestAt) {
              oldestAt = seenAt;
              oldestId = id;
            }
          }
          if (oldestId === undefined) {
            break;
          }
          map.delete(oldestId);
        }
        map.set(message.id, now);
      }
    }
  }

  for (const id of [...map.keys()]) {
    if (!currentIds.has(id)) {
      map.delete(id);
    }
  }

  const byId = new Map(messages.map((m) => [m.id, m]));
  const seen: SeenMessage[] = [];
  for (const [id, seenAt] of map) {
    const message = byId.get(id);
    if (message) {
      seen.push({ message, seenAt });
    }
  }

  return seen;
}