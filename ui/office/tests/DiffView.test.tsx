import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { parseUnifiedDiff } from "../src/model/diff.ts";
import { DiffView } from "../src/components/DiffView.tsx";

describe("c145_view_states", () => {
  it("shows loading, error and empty states in order", () => {
    const { rerender } = render(
      <DiffView
        files={[]}
        text=""
        untracked={[]}
        truncated={false}
        loading
        onRefresh={() => {}}
      />,
    );
    expect(screen.getByText("Loading diff…")).toBeInTheDocument();

    rerender(
      <DiffView
        files={[]}
        text=""
        untracked={[]}
        truncated={false}
        loading={false}
        error="Git failed"
        onRefresh={() => {}}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Git failed");
    expect(screen.queryByText("No changes yet.")).not.toBeInTheDocument();

    rerender(
      <DiffView
        files={[]}
        text=""
        untracked={[]}
        truncated={false}
        onRefresh={() => {}}
      />,
    );
    expect(screen.getByText("No changes yet.")).toBeInTheDocument();
  });

  it("lists files, hunks and untracked paths when data is present", async () => {
    const user = userEvent.setup();
    const onRefresh = vi.fn();
    const text = `diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -1 +1 @@
-old
+new
`;
    render(
      <DiffView
        files={[{ path: "a.txt", added: 1, removed: 1, binary: false }]}
        text={text}
        untracked={["new.txt"]}
        truncated={false}
        onRefresh={onRefresh}
      />,
    );

    expect(screen.getByRole("heading", { name: "a.txt" })).toBeInTheDocument();
    expect(screen.getByText("+1 −1")).toBeInTheDocument();
    expect(screen.getByText("+new")).toBeInTheDocument();
    expect(screen.getByText("New files")).toBeInTheDocument();
    expect(screen.getByText("new.txt")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Refresh" }));
    expect(onRefresh).toHaveBeenCalled();
  });
});

describe("c145_cut_marker_visible", () => {
  it("renders the Diff cut here marker on the last parsed file", () => {
    let text = "";
    for (let i = 0; i < 510; i += 1) {
      text += `diff --git a/f${i}.txt b/f${i}.txt
--- a/f${i}.txt
+++ b/f${i}.txt
@@ -1 +1 @@
+x
`;
    }
    const parsed = parseUnifiedDiff(text);
    render(
      <DiffView
        files={parsed.map((f) => ({
          path: f.path,
          added: 1,
          removed: 0,
          binary: false,
        }))}
        text={text}
        untracked={[]}
        truncated
        onRefresh={() => {}}
      />,
    );
    expect(screen.getByText("Diff cut here")).toBeInTheDocument();
  });
});

describe("c145_truncated_notice", () => {
  it("shows the truncated notice when truncated is true", () => {
    render(
      <DiffView
        files={[{ path: "big.bin", added: null, removed: null, binary: true }]}
        text=""
        untracked={[]}
        truncated
        onRefresh={() => {}}
      />,
    );
    expect(
      screen.getByText("This diff is too large and was cut."),
    ).toBeInTheDocument();
  });
});