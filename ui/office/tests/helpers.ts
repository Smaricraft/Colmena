import type { OfficeEvent, OfficeMessage } from "../src/model/types.ts";

export function event(
  overrides: Partial<OfficeEvent> & {
    id: string;
    time: string;
    agent: OfficeEvent["agent"];
  },
): OfficeEvent {
  return {
    activity: "idle",
    kind: "note",
    text: "",
    ...overrides,
  };
}

export function message(
  overrides: Partial<OfficeMessage> & {
    id: string;
    time: string;
    from: string;
    to: string;
  },
): OfficeMessage {
  return {
    kind: "notice",
    text: "",
    criteria: [],
    ...overrides,
  };
}