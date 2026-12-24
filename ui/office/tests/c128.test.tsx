import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  DisconnectDialog,
  type DisconnectResult,
  type DisconnectTask,
} from "../src/components/DisconnectDialog.tsx";

const TASKS: DisconnectTask[] = [
  {
    id: "t1",
    title: "Add wizard",
    branch: "colmena/add-wizard",
    worktree: "C:/wt/add-wizard",
  },
  {
    id: "t2",
    title: "Fix dialog",
    branch: "colmena/fix-dialog",
    worktree: "C:/wt/fix-dialog",
  },
];

function result(overrides: Partial<DisconnectResult> = {}): DisconnectResult {
  return {
    removed: [],
    failed: [],
    branchesKept: [],
    forgotten: true,
    ...overrides,
  };
}

describe("c128_before_text_and_list", () => {
  it("shows the heading, warning, task list and checkboxes", () => {
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={TASKS}
        onConfirm={async () => result()}
        onClose={() => {}}
      />,
    );

    const dialog = screen.getByTestId("disconnect-dialog");
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(screen.getByRole("heading")).toHaveTextContent("Disconnect Colmena");
    expect(
      screen.getByText(
        "Colmena will forget this project and its tasks. Your files and your git history are not touched.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByTestId("disconnect-worktrees")).not.toBeChecked();
    expect(
      screen.getByText("Also remove the worktrees Colmena made (2)"),
    ).toBeInTheDocument();
    expect(screen.getByText(/Add wizard/)).toBeInTheDocument();
    expect(screen.getByText(/colmena\/add-wizard/)).toBeInTheDocument();
    expect(screen.getByText(/C:\/wt\/add-wizard/)).toBeInTheDocument();
    expect(screen.getByTestId("disconnect-branches")).not.toBeChecked();
    expect(
      screen.getByText("Also delete their branches when they are merged"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Branches that are not merged are always kept."),
    ).toBeInTheDocument();
  });
});

describe("c128_disconnect_needs_worktrees_box", () => {
  it("keeps Disconnect disabled until the worktrees box is checked", async () => {
    const user = userEvent.setup();
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={TASKS}
        onConfirm={async () => result()}
        onClose={() => {}}
      />,
    );

    expect(screen.getByTestId("disconnect-confirm")).toBeDisabled();
    expect(
      screen.getByText(
        "Colmena can only forget this project once its worktrees are removed. Check the box above to remove them.",
      ),
    ).toBeInTheDocument();

    await user.click(screen.getByTestId("disconnect-worktrees"));
    expect(screen.getByTestId("disconnect-confirm")).toBeEnabled();
    expect(
      screen.queryByText(
        "Colmena can only forget this project once its worktrees are removed. Check the box above to remove them.",
      ),
    ).not.toBeInTheDocument();
  });
});

describe("c128_branches_needs_worktrees", () => {
  it("enables the branches box only after the worktrees box is checked", async () => {
    const user = userEvent.setup();
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={TASKS}
        onConfirm={async () => result()}
        onClose={() => {}}
      />,
    );

    expect(screen.getByTestId("disconnect-branches")).toBeDisabled();
    await user.click(screen.getByTestId("disconnect-worktrees"));
    expect(screen.getByTestId("disconnect-branches")).toBeEnabled();
    await user.click(screen.getByTestId("disconnect-worktrees"));
    expect(screen.getByTestId("disconnect-branches")).toBeDisabled();
    expect(screen.getByTestId("disconnect-branches")).not.toBeChecked();
  });
});

describe("c128_no_tasks", () => {
  it("enables Disconnect and hides the checkboxes when there are no tasks", () => {
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () => result()}
        onClose={() => {}}
      />,
    );

    expect(screen.queryByTestId("disconnect-worktrees")).not.toBeInTheDocument();
    expect(screen.queryByTestId("disconnect-branches")).not.toBeInTheDocument();
    expect(screen.getByTestId("disconnect-confirm")).toBeEnabled();
  });
});

describe("c128_cancel_closes", () => {
  it("calls onClose from Cancel", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () => result()}
        onClose={onClose}
      />,
    );
    await user.click(screen.getByTestId("disconnect-cancel"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

describe("c128_confirm_passes_options", () => {
  it("passes the chosen options to onConfirm once", async () => {
    const user = userEvent.setup();
    let resolveConfirm: ((value: DisconnectResult) => void) | undefined;
    const onConfirm = vi.fn(
      () =>
        new Promise<DisconnectResult>((resolve) => {
          resolveConfirm = resolve;
        }),
    );
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={TASKS}
        onConfirm={onConfirm}
        onClose={() => {}}
      />,
    );

    await user.click(screen.getByTestId("disconnect-worktrees"));
    await user.click(screen.getByTestId("disconnect-branches"));
    await user.click(screen.getByTestId("disconnect-confirm"));
    await user.click(screen.getByTestId("disconnect-confirm"));
    expect(onConfirm).toHaveBeenCalledTimes(1);
    expect(onConfirm).toHaveBeenCalledWith({
      removeWorktrees: true,
      deleteBranches: true,
    });
    resolveConfirm?.(result());
    await screen.findByTestId("disconnect-result");
  });
});

describe("c128_running_state", () => {
  it("shows Disconnecting and disables buttons while onConfirm is pending", async () => {
    const user = userEvent.setup();
    let resolveConfirm: ((value: DisconnectResult) => void) | undefined;
    const onConfirm = vi.fn(
      () =>
        new Promise<DisconnectResult>((resolve) => {
          resolveConfirm = resolve;
        }),
    );
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={onConfirm}
        onClose={() => {}}
      />,
    );

    await user.click(screen.getByTestId("disconnect-confirm"));
    expect(screen.getByText("Disconnecting…")).toBeInTheDocument();
    expect(screen.getByTestId("disconnect-confirm")).toBeDisabled();
    expect(screen.getByTestId("disconnect-cancel")).toBeDisabled();

    resolveConfirm?.(result());
    expect(await screen.findByTestId("disconnect-result")).toBeInTheDocument();
  });
});

describe("c128_result_summary_and_plurals", () => {
  it("summarises removed worktrees and deleted branches with plurals", async () => {
    const user = userEvent.setup();
    const { unmount } = render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () =>
          result({
            removed: [
              { id: "t1", branchDeleted: true },
              { id: "t2", branchDeleted: false },
            ],
          })
        }
        onClose={() => {}}
      />,
    );
    await user.click(screen.getByTestId("disconnect-confirm"));
    const summary = await screen.findByTestId("disconnect-result");
    expect(summary).toHaveTextContent("Removed 2 worktrees.");
    expect(summary).toHaveTextContent("Deleted 1 branch.");
    expect(summary).toHaveTextContent("Colmena has forgotten this project.");
    unmount();

    const second = render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () =>
          result({
            removed: [
              { id: "t1", branchDeleted: true },
              { id: "t2", branchDeleted: true },
            ],
          })
        }
        onClose={() => {}}
      />,
    );
    await user.click(screen.getByTestId("disconnect-confirm"));
    const singular = await screen.findByTestId("disconnect-result");
    expect(singular).toHaveTextContent("Removed 2 worktrees.");
    expect(singular).toHaveTextContent("Deleted 2 branches.");
    second.unmount();

    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () =>
          result({
            removed: [{ id: "t1", branchDeleted: false }],
          })
        }
        onClose={() => {}}
      />,
    );
    await user.click(screen.getByTestId("disconnect-confirm"));
    const one = await screen.findByTestId("disconnect-result");
    expect(one).toHaveTextContent("Removed 1 worktree.");
    expect(one).not.toHaveTextContent("Deleted");
  });
});

describe("c128_failed_title_lookup", () => {
  it("uses the task title for failed worktrees and the id when missing", async () => {
    const user = userEvent.setup();
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={TASKS}
        onConfirm={async () =>
          result({
            forgotten: false,
            failed: [
              { id: "t1", reason: "Has uncommitted changes" },
              { id: "missing", reason: "Could not remove" },
            ],
            branchesKept: [
              { id: "t2", branch: "colmena/fix-dialog", reason: "Not merged" },
            ],
          })
        }
        onClose={() => {}}
      />,
    );

    await user.click(screen.getByTestId("disconnect-worktrees"));
    await user.click(screen.getByTestId("disconnect-confirm"));
    const summary = await screen.findByTestId("disconnect-result");
    expect(summary).toHaveTextContent("Kept, because they need your attention:");
    expect(summary).toHaveTextContent("Add wizard: Has uncommitted changes");
    expect(summary).toHaveTextContent("missing: Could not remove");
    expect(summary).toHaveTextContent("Branches kept:");
    expect(summary).toHaveTextContent("colmena/fix-dialog: Not merged");
  });
});

describe("c128_not_forgotten_reason", () => {
  it("shows notForgottenReason or the default still-remembers text", async () => {
    const user = userEvent.setup();
    const { unmount } = render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () =>
          result({
            forgotten: false,
            notForgottenReason:
              "Some worktrees are still there. Fix the ones listed and disconnect again.",
          })
        }
        onClose={() => {}}
      />,
    );
    await user.click(screen.getByTestId("disconnect-confirm"));
    expect(
      await screen.findByText(
        "Some worktrees are still there. Fix the ones listed and disconnect again.",
      ),
    ).toBeInTheDocument();
    unmount();

    render(
      <DisconnectDialog
        projectName="Other"
        tasks={[]}
        onConfirm={async () => result({ forgotten: false })}
        onClose={() => {}}
      />,
    );
    await user.click(screen.getByTestId("disconnect-confirm"));
    expect(
      await screen.findByText("Colmena still remembers this project."),
    ).toBeInTheDocument();
  });
});

describe("c128_escape_before_and_after", () => {
  it("closes on Escape before confirming and after the result, but not while running", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    let resolveConfirm: ((value: DisconnectResult) => void) | undefined;
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={() =>
          new Promise<DisconnectResult>((resolve) => {
            resolveConfirm = resolve;
          })
        }
        onClose={onClose}
      />,
    );

    screen.getByRole("heading").focus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByTestId("disconnect-confirm"));
    screen.getByRole("heading").focus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);

    resolveConfirm?.(result());
    await screen.findByTestId("disconnect-result");
    screen.getByRole("heading").focus();
    await user.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(2);

    await user.click(screen.getByTestId("disconnect-close"));
    expect(onClose).toHaveBeenCalledTimes(3);
  });
});

describe("c128_rejected", () => {
  it("shows Disconnecting failed and enables the buttons again", async () => {
    const user = userEvent.setup();
    render(
      <DisconnectDialog
        projectName="Colmena"
        tasks={[]}
        onConfirm={async () => {
          throw new Error("no");
        }}
        onClose={() => {}}
      />,
    );

    await user.click(screen.getByTestId("disconnect-confirm"));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Disconnecting failed.",
    );
    expect(screen.getByTestId("disconnect-confirm")).toBeEnabled();
    expect(screen.getByTestId("disconnect-cancel")).toBeEnabled();
  });
});

describe("c128_text_is_plain", () => {
  it("renders the project name and task text as plain text", () => {
    const malicious = "<script>alert(1)</script><b>x</b>";
    const { container } = render(
      <DisconnectDialog
        projectName={malicious}
        tasks={[
          {
            id: "t1",
            title: malicious,
            branch: malicious,
            worktree: malicious,
          },
        ]}
        onConfirm={async () => result()}
        onClose={() => {}}
      />,
    );

    expect(screen.getByRole("heading")).toHaveTextContent(
      `Disconnect ${malicious}`,
    );
    expect(screen.getByRole("listitem")).toHaveTextContent(malicious);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});
