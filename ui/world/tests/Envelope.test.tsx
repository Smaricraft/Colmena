import ReactThreeTestRenderer from "@react-three/test-renderer";
import type { Mesh } from "three";
import { describe, expect, it } from "vitest";
import type { Flight } from "../src/model/types.ts";
import { Envelope } from "../src/scene/Envelope.tsx";

function meshColor(mesh: Mesh): string {
  const material = mesh.material as unknown as {
    color: { getHexString: () => string };
  };
  return material.color.getHexString();
}

function flight(overrides: Partial<Flight> & Pick<Flight, "messageId">): Flight {
  return {
    kind: "order",
    color: "#2563eb",
    progress: 0.5,
    from: { x: 0, z: 0 },
    to: { x: 2, z: 2 },
    position: { x: 1, y: 3.5, z: 1 },
    ...overrides,
  };
}

describe("c109_envelope_per_flight", () => {
  it("renders one named box per flight at the flight position", async () => {
    const renderer = await ReactThreeTestRenderer.create(
      <group>
        <Envelope flight={flight({ messageId: "m1" })} />
        <Envelope
          flight={flight({
            messageId: "m2",
            position: { x: -1, y: 2, z: 4 },
          })}
        />
      </group>,
    );

    const first = renderer.scene.findByProps({ name: "envelope-m1" });
    const second = renderer.scene.findByProps({ name: "envelope-m2" });
    expect(first.instance.position.x).toBe(1);
    expect(first.instance.position.y).toBe(3.5);
    expect(first.instance.position.z).toBe(1);
    expect(first.instance.userData.kind).toBe("order");
    expect(second.instance.position.x).toBe(-1);
    expect(second.instance.position.y).toBe(2);
    expect(second.instance.position.z).toBe(4);
  });
});

describe("c109_color_by_kind", () => {
  it("paints each envelope with the flight colour and stores its kind", async () => {
    const renderer = await ReactThreeTestRenderer.create(
      <group>
        <Envelope
          flight={flight({
            messageId: "q1",
            kind: "question",
            color: "#eab308",
          })}
        />
        <Envelope
          flight={flight({
            messageId: "d1",
            kind: "delivery",
            color: "#16a34a",
          })}
        />
      </group>,
    );

    const question = renderer.scene.findByProps({ name: "envelope-q1" });
    const delivery = renderer.scene.findByProps({ name: "envelope-d1" });
    expect(question.instance.userData.kind).toBe("question");
    expect(delivery.instance.userData.kind).toBe("delivery");
    expect(meshColor(question.instance as Mesh)).toBe("eab308");
    expect(meshColor(delivery.instance as Mesh)).toBe("16a34a");
  });
});
