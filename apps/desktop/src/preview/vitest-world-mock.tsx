import { vi } from "vitest";

export const worldViewRender = vi.fn();

vi.mock("./PreviewWorldTab.tsx", () => ({
  PreviewWorldTab: (props: {
    onOpenInOffice?: (id: string) => void;
  }) => {
    worldViewRender(props);
    return (
      <div data-testid="mock-world-view">
        <button
          type="button"
          onClick={() => props.onOpenInOffice?.("sample-1")}
        >
          Open in office
        </button>
      </div>
    );
  },
}));