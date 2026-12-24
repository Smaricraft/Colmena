import { postureAndMarker } from "./labels.ts";
import type { PlacedAgent, Room, WorldAgent, WorldLayout } from "./types.ts";

/** Internal map key for the lobby; no task id can equal this string. */
const LOBBY_BUCKET = "\0colmena:world:lobby";

/** Public room id for the lobby; no task room uses the empty string. */
export const LOBBY_ROOM_ID = "";

const AGENT_CAP = 200;
const TASK_ROOM_CAP = 32;
const SLOTS_PER_ROOM = 12;
const ROOM_SPACING = 7;
const ROOM_SIZE = 6;

export type LayoutBuildingInput = {
  projectName: string;
  agents: readonly WorldAgent[];
};

function slotOffset(j: number): { x: number; z: number } {
  return {
    x: -2.25 + (j % 4) * 1.5,
    z: -1.5 + Math.floor(j / 4) * 1.5,
  };
}

function taskRoomId(agent: WorldAgent): string | undefined {
  if (agent.task === undefined || agent.task.length === 0) {
    return undefined;
  }
  return agent.task;
}

function roomForAgent(
  agent: WorldAgent,
  byId: Map<string, WorldAgent>,
): string {
  const ownTask = taskRoomId(agent);
  if (ownTask !== undefined) {
    return ownTask;
  }
  if (agent.parentId) {
    const parent = byId.get(agent.parentId);
    const parentTask = parent ? taskRoomId(parent) : undefined;
    if (parentTask !== undefined) {
      return parentTask;
    }
  }
  return LOBBY_BUCKET;
}

export function layoutBuilding(input: LayoutBuildingInput): WorldLayout {
  const { projectName, agents: allAgents } = input;
  const floorName = projectName.length > 0 ? projectName : "Project";

  const droppedFromInput = Math.max(0, allAgents.length - AGENT_CAP);
  const agents = allAgents.slice(0, AGENT_CAP);
  const byId = new Map(agents.map((a) => [a.id, a]));

  const byRoom = new Map<string, WorldAgent[]>();
  for (const agent of agents) {
    const roomId = roomForAgent(agent, byId);
    const list = byRoom.get(roomId) ?? [];
    list.push(agent);
    byRoom.set(roomId, list);
  }

  const lobbyAgents = byRoom.get(LOBBY_BUCKET) ?? [];
  byRoom.delete(LOBBY_BUCKET);

  const taskIds = [...byRoom.keys()].sort((a, b) => a.localeCompare(b));
  const keptTaskIds = taskIds.slice(0, TASK_ROOM_CAP);
  const droppedTaskIds = taskIds.slice(TASK_ROOM_CAP);
  const droppedRooms = droppedTaskIds.length;

  let droppedAgents = droppedFromInput;
  for (const taskId of droppedTaskIds) {
    droppedAgents += byRoom.get(taskId)?.length ?? 0;
    byRoom.delete(taskId);
  }

  const roomMetas: Array<{
    id: string;
    kind: Room["kind"];
    label: string;
    agents: WorldAgent[];
  }> = [];
  if (lobbyAgents.length > 0) {
    roomMetas.push({
      id: LOBBY_ROOM_ID,
      kind: "lobby",
      label: "Lobby",
      agents: lobbyAgents,
    });
  }
  for (const taskId of keptTaskIds) {
    roomMetas.push({
      id: taskId,
      kind: "task",
      label: taskId,
      agents: byRoom.get(taskId) ?? [],
    });
  }

  const n = roomMetas.length;
  const cols = Math.ceil(Math.sqrt(n));
  const rawPositions: Array<{ x: number; z: number }> = [];
  for (let i = 0; i < n; i++) {
    const col = i % cols;
    const row = Math.floor(i / cols);
    rawPositions.push({ x: col * ROOM_SPACING, z: row * ROOM_SPACING });
  }

  let shiftX = 0;
  let shiftZ = 0;
  if (n > 0) {
    const xs = rawPositions.map((p) => p.x);
    const zs = rawPositions.map((p) => p.z);
    shiftX = -(Math.min(...xs) + Math.max(...xs)) / 2;
    shiftZ = -(Math.min(...zs) + Math.max(...zs)) / 2;
  }

  const rooms: Room[] = [];
  const placed: PlacedAgent[] = [];

  roomMetas.forEach((meta, i) => {
    const x = rawPositions[i].x + shiftX;
    const z = rawPositions[i].z + shiftZ;
    const sorted = [...meta.agents].sort((a, b) => a.id.localeCompare(b.id));
    const placedIds: string[] = [];
    let overflow = 0;

    sorted.forEach((agent, j) => {
      if (j >= SLOTS_PER_ROOM) {
        overflow += 1;
        return;
      }
      const offset = slotOffset(j);
      const { posture, marker } = postureAndMarker(agent.activity);
      placedIds.push(agent.id);
      placed.push({
        id: agent.id,
        roomId: meta.id,
        x: x + offset.x,
        z: z + offset.z,
        posture,
        marker,
        agent,
      });
    });

    rooms.push({
      id: meta.id,
      kind: meta.kind,
      label: meta.label,
      x,
      z,
      width: ROOM_SIZE,
      depth: ROOM_SIZE,
      agentIds: placedIds,
      overflow,
    });
  });

  return {
    floors: [{ id: "main", name: floorName, rooms }],
    agents: placed,
    droppedRooms,
    droppedAgents,
  };
}