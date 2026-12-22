import { useEffect, useState } from "react";
import type { OfficeEvent, OfficeMessage } from "../model/types.ts";
import type { RosterAgent } from "../model/roster.ts";
import { Timeline } from "./Timeline.tsx";
import "./office.css";

export type TimelineWindowLabel = "5 min" | "15 min" | "1 h";

const WINDOWS: Array<{ label: TimelineWindowLabel; ms: number }> = [
  { label: "5 min", ms: 5 * 60_000 },
  { label: "15 min", ms: 15 * 60_000 },
  { label: "1 h", ms: 60 * 60_000 },
];

export type TimelinePanelProps = {
  agents: readonly RosterAgent[];
  events: readonly OfficeEvent[];
  messages: readonly OfficeMessage[];
  onSelectAgent: (id: string) => void;
};

export function TimelinePanel({
  agents,
  events,
  messages,
  onSelectAgent,
}: TimelinePanelProps) {
  const [windowMs, setWindowMs] = useState(15 * 60_000);
  const [windowLabel, setWindowLabel] =
    useState<TimelineWindowLabel>("15 min");
  const [live, setLive] = useState(true);
  const [end, setEnd] = useState(() => Date.now());
  const [start, setStart] = useState(() => Date.now() - 15 * 60_000);

  useEffect(() => {
    if (!live) {
      return;
    }
    const id = window.setInterval(() => {
      const now = Date.now();
      setEnd(now);
      setStart(now - windowMs);
    }, 1000);
    return () => window.clearInterval(id);
  }, [live, windowMs]);

  function selectWindow(label: TimelineWindowLabel, ms: number) {
    setWindowLabel(label);
    setWindowMs(ms);
    if (live) {
      const now = Date.now();
      setEnd(now);
      setStart(now - ms);
    } else {
      setStart(end - ms);
    }
  }

  function toggleLive() {
    setLive((on) => {
      if (!on) {
        const now = Date.now();
        setEnd(now);
        setStart(now - windowMs);
      }
      return !on;
    });
  }

  return (
    <div className="colmena-office-timeline-panel">
      <div className="colmena-office-timeline-controls">
        {WINDOWS.map(({ label, ms }) => (
          <button
            key={label}
            type="button"
            className="colmena-office-timeline-window-btn"
            aria-pressed={windowLabel === label ? "true" : "false"}
            onClick={() => selectWindow(label, ms)}
          >
            {label}
          </button>
        ))}
        <button
          type="button"
          className="colmena-office-timeline-live-btn"
          aria-pressed={live ? "true" : "false"}
          onClick={toggleLive}
        >
          Live
        </button>
      </div>
      <Timeline
        agents={agents}
        events={events}
        messages={messages}
        start={start}
        end={end}
        onSelectAgent={onSelectAgent}
      />
    </div>
  );
}