import ReactThreeTestRenderer from "@react-three/test-renderer";
import type { Mesh } from "three";
import { describe, expect, it, vi } from "vitest";
import { Character } from "../src/scene/Character.tsx";
import type { Marker, PlacedAgent, Posture } from "../src/model/types.ts";
import { worldAgent } from "./helpers.ts";

function meshColor(mesh: Mesh): string {
  const material = mesh.material as unknown as {
    color: { getHexString: () => string };
  };
  return material.color.getHexString();
}

function placed(overrides: {
  id: string;
  x?: number;
  z?: number;
  posture?: Posture;
  marker?: Marker;
  kind?: string;
}): PlacedAgent {
  const agent = worldAgent({
    id: overrides.id,
    kind: overrides.kind ?? "cursor",
  });
  return {
    id: overrides.id,
    roomId: "lobby",
    x: overrides.x ?? 1,
    z: overrides.z ?? 2,
    posture: overrides.posture ?? "standing",
    marker: overrides.marker ?? null,
    agent,
  };
}

describe("c108_one_group_per_agent", () => {
  it("renders one named group per agent at its position with posture userData", async () => {
    const renderer = await ReactThreeTestRenderer.create(
      <group>
        <Character
          placed={placed({ id: "a", x: 1.5, z: -2, posture: "typing" })}
          selected={false}
          onSelect={() => {}}
          reducedMotion={false}
        />
        <Character
          placed={placed({ id: "b", x: -3, z: 4, posture: "sofa" })}
          selected={false}
          onSelect={() => {}}
          reducedMotion={false}
        />
      </group>,
    );

    const first = renderer.scene.findByProps({ name: "agent-a" });
    const second = renderer.scene.findByProps({ name: "agent-b" });
    expect(first.instance.position.x).toBe(1.5);
    expect(first.instance.position.z).toBe(-2);
    expect(first.instance.userData.posture).toBe("typing");
    expect(first.instance.userData.agentId).toBe("a");
    expect(second.instance.position.x).toBe(-3);
    expect(second.instance.position.z).toBe(4);
    expect(second.instance.userData.posture).toBe("sofa");
    expect(second.instance.userData.agentId).toBe("b");
    expect(first.findAllByType("Mesh").length).toBeGreaterThan(1);
  });
});

describe("c108_posture_props", () => {
  it("gives each posture its named prop and leaves standing without one", async () => {
    const postures: Posture[] = [
      "typing",
      "magnifier",
      "whiteboard",
      "sitting",
      "standing",
      "sofa",
    ];

    for (const posture of postures) {
      const renderer = await ReactThreeTestRenderer.create(
        <Character
          placed={placed({ id: posture, posture })}
          selected={false}
          onSelect={() => {}}
          reducedMotion
        />,
      );
      if (posture === "standing") {
        expect(() =>
          renderer.scene.findByProps({ name: "prop-standing" }),
        ).toThrow();
      } else {
        expect(
          renderer.scene.findByProps({ name: `prop-${posture}` }),
        ).toBeTruthy();
      }
      await renderer.unmount();
    }
  });
});

describe("c108_markers", () => {
  it("shows a yellow question marker or a red cross above the head", async () => {
    const question = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({
          id: "q",
          posture: "sitting",
          marker: "question",
        })}
        selected={false}
        onSelect={() => {}}
        reducedMotion
      />,
    );
    const questionMarker = question.scene.findByProps({
      name: "marker-question",
    });
    expect(questionMarker.instance.position.y).toBeGreaterThan(0.8);
    expect(meshColor(questionMarker.instance as Mesh)).toBe("eab308");

    const cross = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({
          id: "f",
          posture: "standing",
          marker: "cross",
        })}
        selected={false}
        onSelect={() => {}}
        reducedMotion
      />,
    );
    const crossMarker = cross.scene.findByProps({ name: "marker-cross" });
    expect(meshColor(crossMarker.instance as Mesh)).toBe("dc2626");
  });
});

describe("c108_selection_ring", () => {
  it("draws a selection ring only for the selected agent", async () => {
    const selected = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({ id: "a" })}
        selected
        onSelect={() => {}}
        reducedMotion
      />,
    );
    expect(
      selected.scene.findByProps({ name: "selection-ring" }),
    ).toBeTruthy();

    const idle = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({ id: "b" })}
        selected={false}
        onSelect={() => {}}
        reducedMotion
      />,
    );
    expect(() => idle.scene.findByProps({ name: "selection-ring" })).toThrow();
  });
});

describe("c108_click_selects", () => {
  it("calls onSelect with the agent id when the character is clicked", async () => {
    const onSelect = vi.fn();
    const renderer = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({ id: "click-me" })}
        selected={false}
        onSelect={onSelect}
        reducedMotion
      />,
    );
    const group = renderer.scene.findByProps({ name: "agent-click-me" });
    await renderer.fireEvent(group, "onClick");
    expect(onSelect).toHaveBeenCalledWith("click-me");
  });
});

describe("c108_no_animation_when_reduced", () => {
  it("leaves positions unchanged after advancing frames when motion is reduced", async () => {
    const renderer = await ReactThreeTestRenderer.create(
      <Character
        placed={placed({
          id: "still",
          posture: "typing",
          marker: "question",
        })}
        selected={false}
        onSelect={() => {}}
        reducedMotion
      />,
    );

    const snapshot = renderer.scene.allChildren.map((node) => ({
      name: node.instance.name,
      x: node.instance.position.x,
      y: node.instance.position.y,
      z: node.instance.position.z,
      ry: node.instance.rotation.y,
    }));

    await renderer.advanceFrames(10, 0.16);

    const after = renderer.scene.allChildren.map((node) => ({
      name: node.instance.name,
      x: node.instance.position.x,
      y: node.instance.position.y,
      z: node.instance.position.z,
      ry: node.instance.rotation.y,
    }));
    expect(after).toEqual(snapshot);
  });
});
