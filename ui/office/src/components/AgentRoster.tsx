import {
  activityLabel,
  agentKindLabel,
  stateGroup,
} from "../model/labels.ts";
import type { RosterAgent } from "../model/roster.ts";
import { relativeTime } from "../model/time.ts";
import "./office.css";

export type AgentRosterProps = {
  agents: RosterAgent[];
  selectedId?: string;
  onSelect: (id: string) => void;
  now: number;
};

function activityMarkClass(agent: RosterAgent): string {
  const group = stateGroup(agent.activity);
  return `colmena-office-activity-mark colmena-office-activity-mark--${group}`;
}

function quietMinutes(lastTime: number, now: number): number {
  return Math.floor((now - lastTime) / 60_000);
}

export function AgentRoster({
  agents,
  selectedId,
  onSelect,
  now,
}: AgentRosterProps) {
  if (agents.length === 0) {
    return (
      <p className="colmena-office-roster-empty">
        No agents yet. Start a task or turn on demo mode.
      </p>
    );
  }

  return (
    <ul className="colmena-office-roster" data-testid="agent-roster">
      {agents.map((agent) => {
        const pressed = agent.id === selectedId;
        return (
          <li key={agent.id} className="colmena-office-roster-item">
            <button
              type="button"
              className="colmena-office-roster-button"
              data-testid="roster-agent"
              data-agent-id={agent.id}
              data-activity={agent.activity}
              data-stale={agent.stale ? "true" : "false"}
              aria-pressed={pressed ? "true" : "false"}
              onClick={() => onSelect(agent.id)}
            >
              <span className="colmena-office-roster-line">
                <span
                  className={activityMarkClass(agent)}
                  aria-hidden="true"
                />
                <span className="colmena-office-roster-name">{agent.name}</span>
                <span className="colmena-office-roster-muted">
                  {agentKindLabel(agent.kind)}
                </span>
              </span>
              <span className="colmena-office-roster-line">
                <span>{activityLabel(agent.activity)}</span>
                {agent.stale ? (
                  <span className="colmena-office-roster-muted">
                    quiet for {quietMinutes(agent.lastTime, now)}m
                  </span>
                ) : null}
                <span className="colmena-office-roster-muted">
                  {relativeTime(agent.lastTime, now)}
                </span>
              </span>
              <p className="colmena-office-roster-last-text">{agent.lastText}</p>
            </button>
          </li>
        );
      })}
    </ul>
  );
}