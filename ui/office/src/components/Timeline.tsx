import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { activityLabel } from "../model/labels.ts";
import { layoutTimeline } from "../model/timeline.ts";
import type { OfficeEvent, OfficeMessage } from "../model/types.ts";
import type { RosterAgent } from "../model/roster.ts";
import type { TimelineMark } from "../model/timeline.ts";
import { formatLocalHHMM, formatLocalHHMMSS } from "../model/time.ts";
import "./office.css";

const ROW_HEIGHT = 28;
const LABEL_WIDTH = 120;
const AXIS_HEIGHT = 24;
const FALLBACK_WIDTH = 800;

export type TimelineProps = {
  agents: readonly RosterAgent[];
  events: readonly OfficeEvent[];
  messages: readonly OfficeMessage[];
  start: number;
  end: number;
  onSelectAgent: (id: string) => void;
};

type ActiveMark = TimelineMark & { rowName: string };

function axisTicks(start: number, end: number): number[] {
  if (end <= start) {
    return [start];
  }
  const mid = Math.floor((start + end) / 2);
  return [start, mid, end];
}

const ARROW_STROKE_WIDTH: Record<string, number> = {
  order: 2,
  question: 2,
  delivery: 4,
  notice: 2,
};

const ARROW_DASH: Record<string, string | undefined> = {
  order: undefined,
  question: "6 4",
  delivery: undefined,
  notice: "2 4",
};

function arrowClass(kind: string): string {
  return `colmena-office-timeline-arrow colmena-office-timeline-arrow--${kind}`;
}

export function Timeline({
  agents,
  events,
  messages,
  start,
  end,
  onSelectAgent,
}: TimelineProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(FALLBACK_WIDTH);
  const [activeMark, setActiveMark] = useState<ActiveMark | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el || typeof ResizeObserver === "undefined") {
      return;
    }
    const observer = new ResizeObserver((entries) => {
      const next = entries[0]?.contentRect.width ?? 0;
      if (next > 0) {
        setWidth(next);
      }
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const nameById = useMemo(
    () => new Map(agents.map((agent) => [agent.id, agent.name])),
    [agents],
  );

  const plotWidth = Math.max(width - LABEL_WIDTH, 1);
  const layout = layoutTimeline({
    agents,
    events,
    messages,
    start,
    end,
    width: plotWidth,
    rowHeight: ROW_HEIGHT,
  });

  const svgHeight = Math.max(layout.rows.length, 1) * ROW_HEIGHT + AXIS_HEIGHT;
  const showDropped =
    layout.droppedMarks > 0 || layout.droppedArrows > 0;

  const ticks = axisTicks(start, end);

  function showMark(mark: TimelineMark, rowName: string) {
    setActiveMark({ ...mark, rowName });
  }

  function hideMark() {
    setActiveMark(null);
  }

  function onMarkKeyDown(
    event: KeyboardEvent<SVGCircleElement>,
    mark: TimelineMark,
  ) {
    if (event.key === "Enter") {
      event.preventDefault();
      onSelectAgent(mark.agentId);
    }
  }

  return (
    <div
      ref={containerRef}
      className="colmena-office-timeline"
    >
      {showDropped ? (
        <p className="colmena-office-timeline-dropped">
          Some older items are not shown.
        </p>
      ) : null}

      <svg
        data-testid="timeline"
        className="colmena-office-timeline-svg"
        width={width}
        height={svgHeight}
        role="group"
        aria-label="Agent activity timeline"
      >
        <defs>
          <marker
            id="colmena-office-arrowhead"
            markerWidth="8"
            markerHeight="8"
            refX="6"
            refY="4"
            orient="auto"
          >
            <path d="M0,0 L8,4 L0,8 Z" className="colmena-office-timeline-arrowhead" />
          </marker>
        </defs>

        {ticks.map((t) => {
          const x =
            LABEL_WIDTH + ((t - start) / (end - start)) * plotWidth;
          return (
            <g key={t}>
              <line
                x1={x}
                y1={0}
                x2={x}
                y2={svgHeight - AXIS_HEIGHT}
                className="colmena-office-timeline-grid"
              />
              <text
                x={x}
                y={svgHeight - 4}
                className="colmena-office-timeline-axis-label"
                textAnchor="middle"
              >
                {formatLocalHHMM(t)}
              </text>
            </g>
          );
        })}

        {layout.rows.map((row) => (
          <text
            key={`label-${row.agentId}`}
            x={8}
            y={row.y}
            className="colmena-office-timeline-row-label"
            dominantBaseline="middle"
          >
            {row.name}
          </text>
        ))}

        {layout.arrows.map((arrow) => (
          <line
            key={arrow.messageId}
            data-testid="timeline-arrow"
            data-kind={arrow.kind}
            data-message-id={arrow.messageId}
            x1={LABEL_WIDTH + arrow.x}
            y1={arrow.y1}
            x2={LABEL_WIDTH + arrow.x}
            y2={arrow.y2}
            className={arrowClass(arrow.kind)}
            strokeWidth={ARROW_STROKE_WIDTH[arrow.kind] ?? 2}
            strokeDasharray={ARROW_DASH[arrow.kind]}
            markerEnd="url(#colmena-office-arrowhead)"
          />
        ))}

        {layout.rows.flatMap((row) =>
          row.marks.map((mark) => (
            <circle
              key={mark.eventId}
              data-testid="timeline-mark"
              data-activity={mark.activity}
              data-event-id={mark.eventId}
              tabIndex={0}
              role="button"
              cx={LABEL_WIDTH + mark.x}
              cy={row.y}
              r={5}
              className={`colmena-office-timeline-mark colmena-office-timeline-mark--${mark.activity}`}
              onMouseEnter={() => showMark(mark, row.name)}
              onMouseLeave={hideMark}
              onFocus={() => showMark(mark, row.name)}
              onBlur={hideMark}
              onClick={() => onSelectAgent(mark.agentId)}
              onKeyDown={(e) => onMarkKeyDown(e, mark)}
            />
          )),
        )}
      </svg>

      <ul
        data-testid="timeline-text"
        className="colmena-office-sr-only"
      >
        {layout.arrows.map((arrow) => {
          const fromName = nameById.get(arrow.fromId) ?? arrow.fromId;
          const toName = nameById.get(arrow.toId) ?? arrow.toId;
          const line = `${formatLocalHHMM(arrow.time)}, ${fromName} to ${toName}, ${arrow.kind}: ${arrow.text}`;
          return <li key={arrow.messageId}>{line}</li>;
        })}
      </ul>

      {activeMark ? (
        <div
          data-testid="timeline-tooltip"
          role="tooltip"
          className="colmena-office-timeline-tooltip"
        >
          <p>{activityLabel(activeMark.activity)}</p>
          {activeMark.tool ? <p>{activeMark.tool}</p> : null}
          <p>{formatLocalHHMMSS(activeMark.time)}</p>
          <p>{activeMark.text}</p>
        </div>
      ) : null}
    </div>
  );
}