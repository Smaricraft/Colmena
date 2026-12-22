import { describe, expect, it } from "vitest";
import {
  activityLabel,
  agentKindLabel,
  postureAndMarker,
} from "../src/model/labels.ts";
import { layoutBuilding, LOBBY_ROOM_ID } from "../src/model/layout.ts";
import { worldAgent } from "./helpers.ts";

describe("c104_empty_input", () => {
  it("returns no rooms and no placed agents for an empty list", () => {
    const layout = layoutBuilding({ projectName: "", agents: [] });
    expect(layout.floors[0].rooms).toHaveLength(0);
    expect(layout.agents).toHaveLength(0);
    expect(layout.droppedAgents).toBe(0);
    expect(layout.droppedRooms).toBe(0);
    expect(layout.floors[0].name).toBe("Project");
  });
});

describe("c104_rooms_by_task_and_lobby", () => {
  it("creates a lobby and one room per task sorted by task id", () => {
    const layout = layoutBuilding({
      projectName: "Demo",
      agents: [
        worldAgent({ id: "b", task: "task-b" }),
        worldAgent({ id: "a", task: "task-a" }),
        worldAgent({ id: "l" }),
      ],
    });
    const rooms = layout.floors[0].rooms;
    expect(rooms.map((r) => r.id)).toEqual([LOBBY_ROOM_ID, "task-a", "task-b"]);
    expect(rooms[0].label).toBe("Lobby");
    expect(rooms[0].kind).toBe("lobby");
    expect(rooms.slice(1).every((r) => r.kind === "task")).toBe(true);
    expect(layout.floors[0].name).toBe("Demo");
    expect(layout.agents.find((a) => a.id === "l")?.roomId).toBe(LOBBY_ROOM_ID);
  });

  it("separates a task named lobby from the real lobby and assigns distinct roomIds", () => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [
        worldAgent({ id: "task-lobby", task: "lobby" }),
        worldAgent({ id: "no-task" }),
      ],
    });
    const rooms = layout.floors[0].rooms;
    expect(rooms).toHaveLength(2);
    const lobbyRoom = rooms.find((r) => r.kind === "lobby");
    const taskRoom = rooms.find((r) => r.kind === "task" && r.id === "lobby");
    expect(lobbyRoom?.id).toBe(LOBBY_ROOM_ID);
    expect(lobbyRoom?.label).toBe("Lobby");
    expect(taskRoom?.label).toBe("lobby");
    expect(lobbyRoom?.agentIds).toEqual(["no-task"]);
    expect(taskRoom?.agentIds).toEqual(["task-lobby"]);
    expect(layout.agents.find((a) => a.id === "no-task")?.roomId).toBe(
      LOBBY_ROOM_ID,
    );
    expect(layout.agents.find((a) => a.id === "task-lobby")?.roomId).toBe(
      "lobby",
    );
  });
});

describe("c104_subagent_uses_parent_room", () => {
  it("places a subagent in its parent task room when it has no task", () => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [
        worldAgent({ id: "parent", task: "build" }),
        worldAgent({ id: "child", parentId: "parent" }),
      ],
    });
    expect(layout.agents.find((a) => a.id === "child")?.roomId).toBe("build");
  });

  it("does not look beyond the parent for a task room", () => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [
        worldAgent({ id: "grand", task: "far" }),
        worldAgent({ id: "parent", parentId: "grand" }),
        worldAgent({ id: "child", parentId: "parent" }),
      ],
    });
    expect(layout.agents.find((a) => a.id === "child")?.roomId).toBe(
      LOBBY_ROOM_ID,
    );
  });

  it("treats an empty task string as no task for the agent and for parent lookup", () => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [
        worldAgent({ id: "empty-task", task: "" }),
        worldAgent({ id: "parent", task: "" }),
        worldAgent({ id: "child", parentId: "parent" }),
      ],
    });
    expect(layout.agents.find((a) => a.id === "empty-task")?.roomId).toBe(
      LOBBY_ROOM_ID,
    );
    expect(layout.agents.find((a) => a.id === "child")?.roomId).toBe(
      LOBBY_ROOM_ID,
    );
    expect(layout.floors[0].rooms.every((r) => r.id !== LOBBY_ROOM_ID || r.kind === "lobby")).toBe(
      true,
    );
    expect(
      layout.floors[0].rooms.filter((r) => r.kind === "task"),
    ).toHaveLength(0);
  });
});

describe("c104_grid_centred", () => {
  it("centres the room grid on the origin", () => {
    const agents = [];
    for (let i = 1; i <= 4; i++) {
      agents.push(worldAgent({ id: `a${i}`, task: `t${i}` }));
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    const rooms = layout.floors[0].rooms;
    const avgX = rooms.reduce((s, r) => s + r.x, 0) / rooms.length;
    const avgZ = rooms.reduce((s, r) => s + r.z, 0) / rooms.length;
    expect(avgX).toBeCloseTo(0, 5);
    expect(avgZ).toBeCloseTo(0, 5);
  });
});

describe("c104_slots", () => {
  it("places agents on the slot grid inside the room", () => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [
        worldAgent({ id: "z", task: "one" }),
        worldAgent({ id: "a", task: "one" }),
      ],
    });
    const room = layout.floors[0].rooms[0];
    const placed = layout.agents.filter((a) => a.roomId === "one");
    expect(placed[0].x).toBeCloseTo(room.x - 2.25, 5);
    expect(placed[0].z).toBeCloseTo(room.z - 1.5, 5);
    expect(placed[1].x).toBeCloseTo(room.x - 0.75, 5);
  });
});

describe("c104_room_overflow", () => {
  it("counts agents beyond twelve slots in room overflow", () => {
    const agents = [];
    for (let i = 0; i < 13; i++) {
      agents.push(worldAgent({ id: `a${String(i).padStart(2, "0")}`, task: "big" }));
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    const room = layout.floors[0].rooms.find((r) => r.id === "big");
    expect(room?.overflow).toBe(1);
    expect(layout.agents.filter((a) => a.roomId === "big")).toHaveLength(12);
    expect(layout.droppedAgents).toBe(0);
  });
});

describe("c104_room_cap_32", () => {
  it("drops task rooms beyond thirty-two", () => {
    const agents = [];
    for (let i = 0; i < 33; i++) {
      agents.push(worldAgent({ id: `a${i}`, task: `task-${String(i).padStart(2, "0")}` }));
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    expect(layout.droppedRooms).toBe(1);
    expect(layout.floors[0].rooms).toHaveLength(32);
    expect(layout.droppedAgents).toBe(1);
  });
});

describe("c104_agent_cap_200", () => {
  it("keeps only the first two hundred agents", () => {
    const agents = [];
    for (let i = 0; i < 201; i++) {
      agents.push(worldAgent({ id: `agent-${i}`, task: "shared" }));
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    expect(layout.droppedAgents).toBe(1);
    expect(layout.agents).toHaveLength(12);
    expect(layout.floors[0].rooms[0].overflow).toBe(188);
  });
});

describe("c104_prototype_keys", () => {
  it("treats constructor and toString as unknown activities for labels and posture", () => {
    expect(activityLabel("constructor")).toBe("constructor");
    expect(activityLabel("toString")).toBe("toString");
    expect(agentKindLabel("constructor")).toBe("Other agent");
    expect(agentKindLabel("toString")).toBe("Other agent");
    expect(postureAndMarker("constructor")).toEqual({
      posture: "standing",
      marker: null,
    });
    expect(postureAndMarker("toString")).toEqual({
      posture: "standing",
      marker: null,
    });
  });
});

describe("c104_posture_table", () => {
  const rows: Array<[string, string, string | null]> = [
    ["editing", "typing", null],
    ["running", "typing", null],
    ["reading", "magnifier", null],
    ["planning", "whiteboard", null],
    ["delegating", "whiteboard", null],
    ["waiting_permission", "sitting", "question"],
    ["failed", "standing", "cross"],
    ["idle", "sofa", null],
    ["unknown_act", "standing", null],
  ];

  it.each(rows)("activity %s gives posture %s", (activity, posture, marker) => {
    const layout = layoutBuilding({
      projectName: "P",
      agents: [worldAgent({ id: "x", task: "t", activity })],
    });
    const placed = layout.agents[0];
    expect(placed.posture).toBe(posture);
    expect(placed.marker).toBe(marker);
  });
});