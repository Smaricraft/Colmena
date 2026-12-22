import type { RosterAgent } from "./roster.ts";
import { parseTime } from "./time.ts";
import type { OfficeEvent, OfficeMessage } from "./types.ts";

export type TimelineMark = {
  eventId: string;
  agentId: string;
  x: number;
  time: number;
  activity: string;
  kind: string;
  tool?: string;
  text: string;
};

export type TimelineArrow = {
  messageId: string;
  fromId: string;
  toId: string;
  kind: string;
  x: number;
  time: number;
  y1: number;
  y2: number;
  text: string;
};

export type TimelineRow = {
  agentId: string;
  name: string;
  y: number;
  marks: TimelineMark[];
};

export type TimelineLayout = {
  rows: TimelineRow[];
  arrows: TimelineArrow[];
  droppedMarks: number;
  droppedArrows: number;
};

export type LayoutTimelineInput = {
  agents: readonly RosterAgent[];
  events: readonly OfficeEvent[];
  messages: readonly OfficeMessage[];
  start: number;
  end: number;
  width: number;
  rowHeight: number;
};

const MAX_MARKS_PER_ROW = 500;
const MAX_ARROWS = 1000;

function timeToX(t: number, start: number, end: number, width: number): number {
  return ((t - start) / (end - start)) * width;
}

function inWindow(t: number, start: number, end: number): boolean {
  return t >= start && t <= end;
}

function capMarks(marks: TimelineMark[]): { marks: TimelineMark[]; dropped: number } {
  if (marks.length <= MAX_MARKS_PER_ROW) {
    return { marks, dropped: 0 };
  }
  const sorted = [...marks].sort((a, b) => a.time - b.time);
  const dropped = sorted.length - MAX_MARKS_PER_ROW;
  return { marks: sorted.slice(dropped), dropped };
}

function capArrows(arrows: TimelineArrow[]): {
  arrows: TimelineArrow[];
  dropped: number;
} {
  if (arrows.length <= MAX_ARROWS) {
    return { arrows, dropped: 0 };
  }
  const sorted = [...arrows].sort((a, b) => a.time - b.time);
  const dropped = sorted.length - MAX_ARROWS;
  return { arrows: sorted.slice(dropped), dropped };
}

export function layoutTimeline(input: LayoutTimelineInput): TimelineLayout {
  const { agents, events, messages, start, end, width, rowHeight } = input;

  const rowByAgentId = new Map<string, number>();
  const rows: TimelineRow[] = agents.map((agent, i) => {
    rowByAgentId.set(agent.id, i);
    return {
      agentId: agent.id,
      name: agent.name,
      y: i * rowHeight + rowHeight / 2,
      marks: [],
    };
  });

  for (const event of events) {
    const rowIndex = rowByAgentId.get(event.agent.id);
    if (rowIndex === undefined) {
      continue;
    }
    const parsed = parseTime(event.time);
    if (parsed === undefined || !inWindow(parsed, start, end)) {
      continue;
    }
    rows[rowIndex].marks.push({
      eventId: event.id,
      agentId: event.agent.id,
      x: timeToX(parsed, start, end, width),
      time: parsed,
      activity: event.activity,
      kind: event.kind,
      tool: event.tool,
      text: event.text,
    });
  }

  let droppedMarks = 0;
  for (const row of rows) {
    row.marks.sort((a, b) => a.time - b.time);
    const capped = capMarks(row.marks);
    row.marks = capped.marks;
    droppedMarks += capped.dropped;
  }

  const rawArrows: TimelineArrow[] = [];
  for (const message of messages) {
    if (message.from === message.to) {
      continue;
    }
    const fromRow = rowByAgentId.get(message.from);
    const toRow = rowByAgentId.get(message.to);
    if (fromRow === undefined || toRow === undefined) {
      continue;
    }
    const parsed = parseTime(message.time);
    if (parsed === undefined || !inWindow(parsed, start, end)) {
      continue;
    }
    rawArrows.push({
      messageId: message.id,
      fromId: message.from,
      toId: message.to,
      kind: message.kind,
      x: timeToX(parsed, start, end, width),
      time: parsed,
      y1: rows[fromRow].y,
      y2: rows[toRow].y,
      text: message.text,
    });
  }

  rawArrows.sort((a, b) => a.time - b.time);
  const arrowCap = capArrows(rawArrows);

  return {
    rows,
    arrows: arrowCap.arrows,
    droppedMarks,
    droppedArrows: arrowCap.dropped,
  };
}