import { describe, expect, it } from "vitest";
import {
  orthographicZoomForLayout,
  orthographicZoomForSlab,
} from "../src/model/floor.ts";
import { layoutBuilding } from "../src/model/layout.ts";
import { worldAgent } from "./helpers.ts";

describe("c106_orthographic_zoom_fits_floor", () => {
  it("decreases zoom as more task rooms are added", () => {
    const small = layoutBuilding({
      projectName: "P",
      agents: [worldAgent({ id: "a1", task: "one" })],
    });
    const agents = [];
    for (let i = 0; i < 12; i += 1) {
      agents.push(worldAgent({ id: `a${i}`, task: `task-${i}` }));
    }
    const large = layoutBuilding({ projectName: "P", agents });

    const zoomSmall = orthographicZoomForLayout(small);
    const zoomLarge = orthographicZoomForLayout(large);
    expect(zoomLarge).toBeLessThan(zoomSmall);
  });

  it("scales inversely with the floor slab span", () => {
    expect(orthographicZoomForSlab(16, 16)).toBe(18);
    expect(orthographicZoomForSlab(32, 16)).toBe(9);
  });
});