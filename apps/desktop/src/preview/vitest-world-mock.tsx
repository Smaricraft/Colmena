import type { WorldViewProps } from "@colmena/world";
import { vi } from "vitest";

export const worldViewRender = vi.fn();

vi.mock("@colmena/world", () => ({
  makeSampleWorld: (n: number) => ({
    agents: Array.from({ length: Math.min(Math.max(n, 1), 12) }, (_, index) => ({
      id: `sample-${index + 1}`,
      name: `Agent ${index + 1}`,
      kind: "other" as const,
      activity: "idle" as const,
      lastText: "Preview",
      task: "preview",
    })),
    messages: [
      {
        id: "sample-msg",
        time: new Date(0).toISOString(),
        from: "sample-1",
        to: "sample-2",
        kind: "order" as const,
      },
    ],
  }),
  WorldView: (props: WorldViewProps) => {
    worldViewRender(props);
    return (
      <div data-testid="mock-world-view">
        <button
          type="button"
          onClick={() => props.onOpenInOffice("sample-1")}
        >
          Open in office
        </button>
      </div>
    );
  },
}));