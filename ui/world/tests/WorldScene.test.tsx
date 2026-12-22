import { beforeAll, describe, expect, it, vi } from "vitest";
import {
  labelGroupName,
  roomGroupName,
} from "../src/scene/Building.tsx";
import { layoutBuilding } from "../src/model/layout.ts";
import { worldAgent } from "./helpers.ts";

vi.mock("@react-three/drei", () => ({
  Html: () => null,
}));

type TestRenderer = Awaited<
  ReturnType<typeof import("@react-three/test-renderer").create>
>;
type TestInstance = TestRenderer["scene"];

function findByName(
  root: TestInstance,
  name: string,
): TestInstance | undefined {
  return root.findAll((node: TestInstance) => node.instance.name === name)[0];
}

describe("c107_floor_and_rooms", () => {
  let createRenderer: typeof import("@react-three/test-renderer").create;

  beforeAll(async () => {
    ({ create: createRenderer } = await import("@react-three/test-renderer"));
  });

  it("creates floor-main and one room group per room at its layout position", async () => {
    const agents = [
      worldAgent({ id: "a", task: "task-a" }),
      worldAgent({ id: "b", task: "task-b" }),
    ];
    const layout = layoutBuilding({ projectName: "P", agents });
    const { Building } = await import("../src/scene/Building.tsx");

    const renderer = await createRenderer(<Building layout={layout} />);
    await renderer.advanceFrames(1, 1);

    const floor = findByName(renderer.scene, "floor-main");
    expect(floor).toBeDefined();

    const rooms = layout.floors[0].rooms;
    rooms.forEach((room, index) => {
      const group = findByName(renderer.scene, roomGroupName(room, index));
      expect(group).toBeDefined();
      expect(group!.instance.position.x).toBeCloseTo(room.x, 4);
      expect(group!.instance.position.z).toBeCloseTo(room.z, 4);
    });
  });
});

describe("c107_labels", () => {
  let createRenderer: typeof import("@react-three/test-renderer").create;

  beforeAll(async () => {
    ({ create: createRenderer } = await import("@react-three/test-renderer"));
  });

  it("creates a label group per room and appends +N when overflow is positive", async () => {
    const agents = [];
    for (let i = 0; i < 13; i++) {
      agents.push(worldAgent({ id: `a${i}`, task: "crowded" }));
    }
    const layout = layoutBuilding({ projectName: "P", agents });
    const room = layout.floors[0].rooms.find((r) => r.id === "crowded");
    expect(room?.overflow).toBe(1);

    const { Building } = await import("../src/scene/Building.tsx");
    const renderer = await createRenderer(<Building layout={layout} />);
    await renderer.advanceFrames(1, 1);

    const rooms = layout.floors[0].rooms;
    const crowdedIndex = rooms.findIndex((r) => r.id === "crowded");
    const label = findByName(
      renderer.scene,
      labelGroupName(rooms[crowdedIndex], crowdedIndex),
    );
    expect(label).toBeDefined();
    expect(label!.instance.userData.text).toBe("crowded +1");
  });
});