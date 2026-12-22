import type { KeyboardEvent } from "react";
import { activityLabel, postureAndMarker } from "../model/labels.ts";
import type { Room, WorldAgent, WorldLayout, WorldMessage } from "../model/types.ts";
import "./AgentList.css";

export type AgentListProps = {
  layout: WorldLayout;
  agents: readonly WorldAgent[];
  messages: readonly WorldMessage[];
  now: number;
  selectedId?: string;
  onSelect: (id: string) => void;
};

const AGENT_CAP = 200;
const LAST_MESSAGE_MS = 10_000;

type AgentRoomMeta = {
  roomId: string;
  isLobby: boolean;
};

function agentRoomMeta(
  agent: WorldAgent,
  byId: Map<string, WorldAgent>,
): AgentRoomMeta {
  if (agent.task) {
    return { roomId: agent.task, isLobby: false };
  }
  if (agent.parentId) {
    const parent = byId.get(agent.parentId);
    if (parent?.task) {
      return { roomId: parent.task, isLobby: false };
    }
  }
  return { roomId: "lobby", isLobby: true };
}

function roomMatchesMeta(room: Room, meta: AgentRoomMeta): boolean {
  if (meta.isLobby) {
    return room.id === "lobby" && room.label === "Lobby";
  }
  return room.id === meta.roomId && room.label === meta.roomId;
}

function agentsForRoom(
  room: Room,
  capped: readonly WorldAgent[],
  byId: Map<string, WorldAgent>,
): WorldAgent[] {
  const list = capped.filter((agent) =>
    roomMatchesMeta(room, agentRoomMeta(agent, byId)),
  );
  list.sort((a, b) => a.id.localeCompare(b.id));
  return list;
}

function agentsNotShownInWorld(
  layout: WorldLayout,
  agents: readonly WorldAgent[],
): WorldAgent[] {
  const rooms = layout.floors[0]?.rooms ?? [];
  const capped = agents.slice(0, AGENT_CAP);
  const byId = new Map(capped.map((a) => [a.id, a]));
  const beyondCap = agents.slice(AGENT_CAP);
  const droppedInLayout = capped.filter(
    (agent) =>
      !rooms.some((room) =>
        roomMatchesMeta(room, agentRoomMeta(agent, byId)),
      ),
  );
  const combined = [...beyondCap, ...droppedInLayout];
  combined.sort((a, b) => a.id.localeCompare(b.id));
  return combined;
}

function markerHint(activity: string): string | null {
  const { marker } = postureAndMarker(activity);
  if (marker === "question") {
    return "waiting for you";
  }
  if (marker === "cross") {
    return "failed";
  }
  return null;
}

function latestMessageLine(
  messages: readonly WorldMessage[],
  agents: readonly WorldAgent[],
  now: number,
): string | null {
  if (messages.length === 0) {
    return null;
  }
  const sorted = [...messages].sort(
    (a, b) => Date.parse(b.time) - Date.parse(a.time),
  );
  const message = sorted[0];
  const seenAt = Date.parse(message.time);
  if (!Number.isFinite(seenAt) || now - seenAt >= LAST_MESSAGE_MS) {
    return null;
  }
  const byId = new Map(agents.map((a) => [a.id, a]));
  const fromName = byId.get(message.from)?.name ?? message.from;
  const toName = byId.get(message.to)?.name ?? message.to;
  return `${fromName} to ${toName}: ${message.kind}`;
}

function onAgentKeyDown(
  event: KeyboardEvent<HTMLButtonElement>,
  id: string,
  onSelect: (id: string) => void,
) {
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    onSelect(id);
  }
}

export function AgentList({
  layout,
  agents,
  messages,
  now,
  selectedId,
  onSelect,
}: AgentListProps) {
  const rooms = layout.floors[0]?.rooms ?? [];
  const capped = agents.slice(0, AGENT_CAP);
  const byId = new Map(capped.map((a) => [a.id, a]));
  const notShown = agentsNotShownInWorld(layout, agents);
  const lastLine = latestMessageLine(messages, agents, now);

  if (agents.length === 0) {
    return (
      <aside
        className="colmena-world-agent-list"
        data-testid="world-agent-list"
      >
        <h2 className="colmena-world-agent-list-heading">Agents</h2>
        <p className="colmena-world-agent-list-empty">
          No agents yet. Start a task or turn on demo mode.
        </p>
      </aside>
    );
  }

  function renderAgentButton(agent: WorldAgent) {
    const hint = markerHint(agent.activity);
    const pressed = agent.id === selectedId;
    return (
      <button
        key={agent.id}
        type="button"
        className="colmena-world-agent-button"
        data-testid="world-agent"
        data-agent-id={agent.id}
        aria-pressed={pressed ? "true" : "false"}
        onClick={() => onSelect(agent.id)}
        onKeyDown={(event) => onAgentKeyDown(event, agent.id, onSelect)}
      >
        <span className="colmena-world-agent-name">{agent.name}</span>
        <span className="colmena-world-agent-activity">
          {activityLabel(agent.activity)}
        </span>
        {hint ? (
          <span className="colmena-world-agent-marker">{hint}</span>
        ) : null}
      </button>
    );
  }

  return (
    <aside
      className="colmena-world-agent-list"
      data-testid="world-agent-list"
    >
      <h2 className="colmena-world-agent-list-heading">Agents</h2>

      {rooms.map((room) => {
        const roomAgents = agentsForRoom(room, capped, byId);
        if (roomAgents.length === 0) {
          return null;
        }
        return (
          <section
            key={`${room.id}:${room.label}`}
            className="colmena-world-agent-room"
            data-room-id={room.id}
            data-room-label={room.label}
          >
            <h3 className="colmena-world-agent-room-label">{room.label}</h3>
            <div className="colmena-world-agent-room-agents">
              {roomAgents.map(renderAgentButton)}
            </div>
          </section>
        );
      })}

      {notShown.length > 0 ? (
        <section
          className="colmena-world-agent-room colmena-world-agent-room--hidden"
          data-room-label="Not shown in the world"
        >
          <h3 className="colmena-world-agent-room-label">
            Not shown in the world
          </h3>
          <div className="colmena-world-agent-room-agents">
            {notShown.map(renderAgentButton)}
          </div>
        </section>
      ) : null}

      {lastLine ? (
        <p className="colmena-world-last-message" data-testid="world-last-message">
          {lastLine}
        </p>
      ) : null}
    </aside>
  );
}