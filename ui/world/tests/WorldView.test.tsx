import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ReactNode } from "react";
import { WorldView } from "../src/components/WorldView.tsx";
import { resetWebGLCacheForTests } from "../src/webgl.ts";
import { worldAgent } from "./helpers.ts";

const baseProps = {
  projectName: "Demo",
  agents: [worldAgent({ id: "a1", task: "t1" })],
  messages: [] as const,
  onSelect: () => {},
  onOpenInOffice: () => {},
};

vi.mock("@react-three/fiber", async () => {
  return {
    Canvas: ({
      children,
      frameloop,
      camera,
    }: {
      children: ReactNode;
      frameloop?: string;
      camera?: { zoom?: number };
    }) => (
      <div
        data-testid="mock-r3f-canvas"
        data-frameloop={frameloop ?? ""}
        data-camera-zoom={camera?.zoom ?? ""}
      >
        {children}
      </div>
    ),
    useFrame: () => {},
  };
});

const hasWebGLMock = vi.fn(() => false);

vi.mock("../src/webgl.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../src/webgl.ts")>();
  return {
    ...actual,
    hasWebGL: () => hasWebGLMock(),
  };
});

describe("c106_fallback_without_webgl", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("shows the fallback text when WebGL is unavailable", () => {
    hasWebGLMock.mockReturnValue(false);
    render(<WorldView {...baseProps} />);
    expect(screen.getByTestId("world-fallback")).toHaveTextContent(
      "The 3D view needs WebGL",
    );
    expect(screen.getByTestId("world-agent-list")).toBeInTheDocument();
  });
});

describe("c106_camera_zoom_from_layout", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("passes slab-derived orthographic zoom on the camera", async () => {
    hasWebGLMock.mockReturnValue(true);
    const { orthographicZoomForLayout } = await import("../src/model/floor.ts");
    const { layoutBuilding } = await import("../src/model/layout.ts");
    const layout = layoutBuilding({
      projectName: baseProps.projectName,
      agents: baseProps.agents,
    });
    render(<WorldView {...baseProps} />);
    const zoom = Number(
      screen.getByTestId("mock-r3f-canvas").getAttribute("data-camera-zoom"),
    );
    expect(zoom).toBe(orthographicZoomForLayout(layout));
  });
});

describe("c106_canvas_with_webgl", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("renders the canvas container when WebGL is available", () => {
    hasWebGLMock.mockReturnValue(true);
    render(<WorldView {...baseProps} />);
    expect(screen.getByTestId("world-canvas")).toBeInTheDocument();
    expect(screen.queryByTestId("world-fallback")).not.toBeInTheDocument();
    expect(screen.getByTestId("mock-r3f-canvas")).toBeInTheDocument();
  });
});

describe("c106_reduced_motion_demand", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
    vi.stubGlobal("matchMedia", undefined);
  });

  it("uses demand frameloop when reduced motion is preferred", () => {
    hasWebGLMock.mockReturnValue(true);
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(prefers-reduced-motion: reduce)",
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }));

    render(<WorldView {...baseProps} />);
    expect(screen.getByTestId("mock-r3f-canvas")).toHaveAttribute(
      "data-frameloop",
      "demand",
    );
  });
});

const flightsPassed: Array<readonly unknown[]> = [];

vi.mock("../src/scene/WorldScene.tsx", () => ({
  WorldScene: ({ flights }: { flights: readonly unknown[] }) => {
    flightsPassed.push(flights);
    return <group name="world-scene-stub" />;
  },
}));

describe("c106_no_flights_when_reduced", () => {
  afterEach(() => {
    flightsPassed.length = 0;
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("passes no flights to WorldScene when reduced motion is on", async () => {
    hasWebGLMock.mockReturnValue(true);
    const { FlightDriver } = await import("../src/scene/FlightDriver.tsx");
    const { create } = await import("@react-three/test-renderer");
    const { layoutBuilding } = await import("../src/model/layout.ts");
    const layout = layoutBuilding({ projectName: "P", agents: baseProps.agents });
    const seen = [
      {
        message: {
          id: "m1",
          time: new Date().toISOString(),
          from: "a1",
          to: "a1",
          kind: "order",
        },
        seenAt: Date.now() - 500,
      },
    ];

    const renderer = await create(
      <FlightDriver
        seen={seen}
        layout={layout}
        reducedMotion={true}
        onSelect={() => {}}
      />,
    );

    await renderer.advanceFrames(2, 16);

    const last = flightsPassed.at(-1);
    expect(last).toEqual([]);
  });
});

describe("c106_selected_card", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("shows WorldCard for the selected agent with and without WebGL", () => {
    const onSelect = vi.fn();
    const onOpenInOffice = vi.fn();
    const props = {
      ...baseProps,
      selectedId: "a1",
      criteria: { a1: ["C-106"] },
      onSelect,
      onOpenInOffice,
    };

    hasWebGLMock.mockReturnValue(false);
    const { rerender } = render(<WorldView {...props} />);
    expect(screen.getByTestId("world-card")).toBeInTheDocument();
    expect(screen.getByText("C-106")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open in office" }));
    expect(onOpenInOffice).toHaveBeenCalledWith("a1");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onSelect).toHaveBeenCalledWith(undefined);

    hasWebGLMock.mockReturnValue(true);
    rerender(<WorldView {...props} />);
    expect(screen.getByTestId("world-card")).toBeInTheDocument();
    expect(screen.getByTestId("world-canvas")).toBeInTheDocument();
  });

  it("hides WorldCard when selectedId is missing or unknown", () => {
    hasWebGLMock.mockReturnValue(false);
    const { rerender } = render(<WorldView {...baseProps} />);
    expect(screen.queryByTestId("world-card")).not.toBeInTheDocument();

    rerender(<WorldView {...baseProps} selectedId="missing" />);
    expect(screen.queryByTestId("world-card")).not.toBeInTheDocument();
  });
});

describe("c106_debug_fps", () => {
  afterEach(() => {
    hasWebGLMock.mockReturnValue(false);
    resetWebGLCacheForTests();
  });

  it("shows world-fps only when debug is on and WebGL is available", () => {
    hasWebGLMock.mockReturnValue(true);
    const { rerender } = render(<WorldView {...baseProps} debug />);
    expect(screen.getByTestId("world-fps")).toHaveTextContent(/fps/);

    rerender(<WorldView {...baseProps} />);
    expect(screen.queryByTestId("world-fps")).not.toBeInTheDocument();

    hasWebGLMock.mockReturnValue(false);
    rerender(<WorldView {...baseProps} debug />);
    expect(screen.queryByTestId("world-fps")).not.toBeInTheDocument();
  });
});
