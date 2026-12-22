import {
  useId,
  useMemo,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react";
import { activityLabel, agentKindLabel } from "../model/labels.ts";
import type { RosterAgent } from "../model/roster.ts";
import { parseTime } from "../model/time.ts";
import type { OfficeEvent, OfficeEventKind } from "../model/types.ts";
import "./office.css";
import "./AgentPanel.css";

export type AgentPanelProps = {
  agent?: RosterAgent;
  events: OfficeEvent[];
  chat?: ReactNode;
  terminal?: ReactNode;
  diff?: ReactNode;
  onOpenPermission?: () => void;
};

type PanelTab = "activity" | "chat" | "terminal" | "diff";
type ActivityFilter = "all" | "tools" | "permissions" | "errors";

const MAX_ACTIVITY_ROWS = 200;

const FILTERS: Array<{ id: ActivityFilter; label: string }> = [
  { id: "all", label: "All" },
  { id: "tools", label: "Tools" },
  { id: "permissions", label: "Permissions" },
  { id: "errors", label: "Errors" },
];

const EVENT_KIND_LABELS: Record<OfficeEventKind, string> = {
  session_started: "Session started",
  session_ended: "Session ended",
  tool_started: "Tool started",
  tool_finished: "Tool finished",
  permission_requested: "Permission requested",
  permission_resolved: "Permission resolved",
  subagent_started: "Subagent started",
  subagent_finished: "Subagent finished",
  message: "Message",
  error: "Error",
  note: "Note",
  unknown: "Unknown",
};

function eventKindLabel(kind: OfficeEventKind | string): string {
  if (Object.hasOwn(EVENT_KIND_LABELS, kind)) {
    return EVENT_KIND_LABELS[kind as OfficeEventKind];
  }
  return kind;
}

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function localHms(ms: number): string {
  const date = new Date(ms);
  return `${pad2(date.getHours())}:${pad2(date.getMinutes())}:${pad2(date.getSeconds())}`;
}

function matchesFilter(event: OfficeEvent, filter: ActivityFilter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "tools":
      return event.kind === "tool_started" || event.kind === "tool_finished";
    case "permissions":
      return (
        event.kind === "permission_requested" ||
        event.kind === "permission_resolved"
      );
    case "errors":
      return event.kind === "error" || event.activity === "failed";
  }
}

type TimedEvent = {
  event: OfficeEvent;
  time: number;
  index: number;
};

function agentActivity(
  events: readonly OfficeEvent[],
  agentId: string,
  filter: ActivityFilter,
): TimedEvent[] {
  const timed: TimedEvent[] = [];
  events.forEach((event, index) => {
    if (event.agent.id !== agentId) {
      return;
    }
    const time = parseTime(event.time);
    if (time === undefined) {
      return;
    }
    if (!matchesFilter(event, filter)) {
      return;
    }
    timed.push({ event, time, index });
  });
  timed.sort((a, b) => {
    if (a.time !== b.time) {
      return b.time - a.time;
    }
    return b.index - a.index;
  });
  return timed.slice(0, MAX_ACTIVITY_ROWS);
}

export function AgentPanel({
  agent,
  events,
  chat,
  terminal,
  diff,
  onOpenPermission,
}: AgentPanelProps) {
  const reactId = useId();
  const [tab, setTab] = useState<PanelTab>("activity");
  const [filter, setFilter] = useState<ActivityFilter>("all");
  const tabs = useMemo(() => {
    const list: Array<{ id: PanelTab; label: string }> = [
      { id: "activity", label: "Activity" },
    ];
    if (chat !== undefined) {
      list.push({ id: "chat", label: "Chat" });
    }
    if (terminal !== undefined) {
      list.push({ id: "terminal", label: "Terminal" });
    }
    if (diff !== undefined) {
      list.push({ id: "diff", label: "Diff" });
    }
    return list;
  }, [chat, terminal, diff]);

  const activeTab: PanelTab = tabs.some((item) => item.id === tab)
    ? tab
    : "activity";

  const rows = useMemo(() => {
    if (!agent) {
      return [];
    }
    return agentActivity(events, agent.id, filter);
  }, [agent, events, filter]);

  if (!agent) {
    return (
      <div className="colmena-office colmena-office-agent-panel">
        <p className="colmena-office-agent-panel-empty">
          Choose an agent in the roster or the timeline.
        </p>
      </div>
    );
  }

  function tabDomId(id: PanelTab): string {
    return `${reactId}-tab-${id}`;
  }

  function panelDomId(id: PanelTab): string {
    return `${reactId}-panel-${id}`;
  }

  function selectTab(next: PanelTab) {
    setTab(next);
  }

  function onTabKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (tabs.length < 2) {
      return;
    }
    const current = tabs.findIndex((item) => item.id === activeTab);
    let next = current;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      next = (current + 1) % tabs.length;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      next = (current - 1 + tabs.length) % tabs.length;
    } else if (event.key === "Home") {
      next = 0;
    } else if (event.key === "End") {
      next = tabs.length - 1;
    } else {
      return;
    }
    event.preventDefault();
    const nextTab = tabs[next];
    if (!nextTab) {
      return;
    }
    selectTab(nextTab.id);
    const button = document.getElementById(tabDomId(nextTab.id));
    button?.focus();
  }

  return (
    <div className="colmena-office colmena-office-agent-panel">
      <header
        className="colmena-office-agent-header"
        data-testid="agent-header"
      >
        <span className="colmena-office-agent-header-name" title={agent.name}>
          {agent.name}
        </span>
        <span className="colmena-office-agent-header-muted">
          {agentKindLabel(agent.kind)}
        </span>
        <span>{activityLabel(agent.activity)}</span>
        {agent.task ? (
          <span
            className="colmena-office-agent-header-muted"
            title={agent.task}
          >
            {agent.task}
          </span>
        ) : null}
        {agent.branch ? (
          <span
            className="colmena-office-agent-header-muted"
            title={agent.branch}
          >
            {agent.branch}
          </span>
        ) : null}
      </header>

      {agent.activity === "waiting_permission" ? (
        <div
          className="colmena-office-permission-banner"
          data-testid="permission-banner"
          role="status"
        >
          <span>This agent is waiting for your permission.</span>
          {onOpenPermission ? (
            <button
              type="button"
              className="colmena-office-permission-answer"
              onClick={onOpenPermission}
            >
              Answer
            </button>
          ) : null}
        </div>
      ) : null}

      <div
        className="colmena-office-agent-tabs"
        role="tablist"
        aria-label="Agent panel"
      >
        {tabs.map((item) => {
          const selected = item.id === activeTab;
          return (
            <button
              key={item.id}
              type="button"
              role="tab"
              id={tabDomId(item.id)}
              className="colmena-office-agent-tab"
              aria-selected={selected ? "true" : "false"}
              aria-controls={panelDomId(item.id)}
              tabIndex={selected ? 0 : -1}
              onClick={() => selectTab(item.id)}
              onKeyDown={onTabKeyDown}
            >
              {item.label}
            </button>
          );
        })}
      </div>

      {activeTab === "activity" ? (
        <div
          role="tabpanel"
          id={panelDomId("activity")}
          aria-labelledby={tabDomId("activity")}
          className="colmena-office-agent-tabpanel"
        >
          <div className="colmena-office-activity-filters">
            {FILTERS.map((item) => (
              <button
                key={item.id}
                type="button"
                className="colmena-office-activity-filter"
                aria-pressed={filter === item.id ? "true" : "false"}
                onClick={() => setFilter(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>
          <ul className="colmena-office-activity-list">
            {rows.map(({ event, time }) => {
              const kindLabel = eventKindLabel(event.kind);
              return (
                <li
                  key={event.id}
                  className="colmena-office-activity-row"
                  data-testid="activity-row"
                  data-kind={event.kind}
                >
                  <span className="colmena-office-activity-time">
                    {localHms(time)}
                  </span>
                  <span className="colmena-office-activity-kind">
                    {kindLabel}
                  </span>
                  {event.tool ? (
                    <span
                      className="colmena-office-activity-tool"
                      title={event.tool}
                    >
                      {event.tool}
                    </span>
                  ) : null}
                  <span
                    className="colmena-office-activity-text"
                    title={event.text}
                  >
                    {event.text}
                  </span>
                </li>
              );
            })}
          </ul>
        </div>
      ) : null}

      {activeTab === "chat" ? (
        <div
          role="tabpanel"
          id={panelDomId("chat")}
          aria-labelledby={tabDomId("chat")}
          className="colmena-office-agent-tabpanel"
        >
          {chat}
        </div>
      ) : null}

      {activeTab === "terminal" ? (
        <div
          role="tabpanel"
          id={panelDomId("terminal")}
          aria-labelledby={tabDomId("terminal")}
          className="colmena-office-agent-tabpanel"
        >
          {terminal}
        </div>
      ) : null}

      {activeTab === "diff" ? (
        <div
          role="tabpanel"
          id={panelDomId("diff")}
          aria-labelledby={tabDomId("diff")}
          className="colmena-office-agent-tabpanel"
        >
          {diff}
        </div>
      ) : null}
    </div>
  );
}
