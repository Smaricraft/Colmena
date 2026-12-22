import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  FirstRunWizard,
  type AgentInfo,
  type FirstRunWizardProps,
  type ProjectCheck,
} from "../src/components/FirstRunWizard.tsx";

const INSTALLED: AgentInfo[] = [
  { id: "claude-code", name: "Claude Code", installed: true, version: "1.0.0" },
  { id: "grok-build", name: "Grok Build", installed: false },
  { id: "opencode", name: "OpenCode", installed: true },
];

function props(
  overrides: Partial<FirstRunWizardProps> = {},
): FirstRunWizardProps {
  return {
    mode: "first-run",
    canPickFolder: true,
    onPickFolder: async () => null,
    onCheckProject: async () => ({
      ok: true,
      root: "C:/repo",
      name: "repo",
      branch: "main",
    }),
    onDetectAgents: async () => INSTALLED,
    onTryDemo: () => {},
    onFinish: () => {},
    ...overrides,
  };
}

async function goToProject(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByTestId("wizard-next"));
}

async function checkOk(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByTestId("first-run-folder"), "C:/repo");
  await user.click(screen.getByTestId("wizard-check"));
  await screen.findByTestId("wizard-check-result");
}

describe("c127_welcome_and_demo", () => {
  it("shows the welcome copy and calls onTryDemo", async () => {
    const user = userEvent.setup();
    const onTryDemo = vi.fn();
    render(<FirstRunWizard {...props({ onTryDemo })} />);

    expect(screen.getByTestId("first-run")).toHaveAttribute("role", "dialog");
    expect(screen.getByTestId("first-run")).toHaveAttribute("aria-modal", "true");
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent(
      "Welcome to Colmena",
    );
    expect(
      screen.getByText(
        "Colmena shows what your AI agents are doing and lets you give them work, each in its own copy of your project.",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "You can look around first with simulated agents, or connect your project now.",
      ),
    ).toBeInTheDocument();

    await user.click(screen.getByTestId("wizard-demo"));
    expect(onTryDemo).toHaveBeenCalledTimes(1);
  });
});

describe("c127_step_indicator_and_modes", () => {
  it("numbers first-run steps out of 4 and connect steps out of 3", async () => {
    const user = userEvent.setup();
    const { rerender } = render(<FirstRunWizard {...props()} />);
    expect(screen.getByTestId("wizard-step")).toHaveTextContent("Step 1 of 4");
    await goToProject(user);
    expect(screen.getByTestId("wizard-step")).toHaveTextContent("Step 2 of 4");

    rerender(<FirstRunWizard {...props({ mode: "connect" })} />);
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your project");
    expect(screen.getByTestId("wizard-step")).toHaveTextContent("Step 1 of 3");
    expect(screen.getByTestId("wizard-cancel")).toBeInTheDocument();
    expect(screen.queryByTestId("wizard-back")).not.toBeInTheDocument();
  });
});

describe("c127_back_and_next", () => {
  it("moves between welcome, project, agents and done", async () => {
    const user = userEvent.setup();
    render(<FirstRunWizard {...props()} />);

    await goToProject(user);
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your project");
    await user.click(screen.getByTestId("wizard-back"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent(
      "Welcome to Colmena",
    );

    await goToProject(user);
    await checkOk(user);
    await user.click(screen.getByTestId("wizard-next"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your agents");
    await user.click(screen.getByTestId("wizard-back"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your project");
    await user.click(screen.getByTestId("wizard-next"));
    await user.click(screen.getByTestId("wizard-next"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Ready");
    await user.click(screen.getByTestId("wizard-back"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your agents");
  });
});

describe("c127_escape", () => {
  it("ignores Escape in first-run and cancels in connect mode", async () => {
    const user = userEvent.setup();
    const onCancel = vi.fn();
    const { rerender } = render(<FirstRunWizard {...props({ onCancel })} />);
    screen.getByTestId("wizard-heading").focus();
    await user.keyboard("{Escape}");
    expect(onCancel).not.toHaveBeenCalled();

    rerender(
      <FirstRunWizard {...props({ mode: "connect", onCancel })} />,
    );
    screen.getByTestId("wizard-heading").focus();
    await user.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledTimes(1);
    await user.click(screen.getByTestId("wizard-cancel"));
    expect(onCancel).toHaveBeenCalledTimes(2);
  });
});

describe("c127_pick_folder", () => {
  it("hides the picker when canPickFolder is false and fills the field when it returns a path", async () => {
    const user = userEvent.setup();
    const onPickFolder = vi.fn(async () => "C:/picked");
    const { rerender } = render(
      <FirstRunWizard {...props({ canPickFolder: false, onPickFolder })} />,
    );
    await goToProject(user);
    expect(screen.queryByTestId("wizard-pick")).not.toBeInTheDocument();

    rerender(
      <FirstRunWizard {...props({ canPickFolder: true, onPickFolder })} />,
    );
    await user.click(screen.getByTestId("wizard-pick"));
    expect(onPickFolder).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("first-run-folder")).toHaveValue("C:/picked");
  });

  it("shows a picker error when onPickFolder rejects", async () => {
    const user = userEvent.setup();
    render(
      <FirstRunWizard
        {...props({
          onPickFolder: async () => {
            throw new Error("nope");
          },
        })}
      />,
    );
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-pick"));
    expect(await screen.findByTestId("wizard-check-error")).toHaveTextContent(
      "Could not open the folder picker.",
    );
  });
});

describe("c127_check_ok_and_error", () => {
  it("shows the found project or the check error and gates Next", async () => {
    const user = userEvent.setup();
    const onCheckProject = vi.fn(
      async (path: string): Promise<ProjectCheck> => {
        if (path === "C:/bad") {
          return { ok: false, error: "Not a git repository" };
        }
        return { ok: true, root: "C:/repo", name: "repo" };
      },
    );
    render(<FirstRunWizard {...props({ onCheckProject })} />);
    await goToProject(user);

    await user.type(screen.getByTestId("first-run-folder"), "  C:/repo  ");
    await user.click(screen.getByTestId("wizard-check"));
    expect(await screen.findByTestId("wizard-check-result")).toHaveTextContent(
      "Found repo",
    );
    expect(onCheckProject).toHaveBeenCalledWith("C:/repo");
    expect(screen.getByTestId("wizard-next")).toBeEnabled();

    await user.clear(screen.getByTestId("first-run-folder"));
    await user.type(screen.getByTestId("first-run-folder"), "C:/bad");
    await user.click(screen.getByTestId("wizard-check"));
    expect(await screen.findByTestId("wizard-check-error")).toHaveTextContent(
      "Not a git repository",
    );
    expect(screen.getByTestId("wizard-check-error")).toHaveAttribute(
      "role",
      "alert",
    );
    expect(screen.getByTestId("wizard-next")).toBeDisabled();
  });
});

describe("c127_check_rejected", () => {
  it("shows Could not check this folder when onCheckProject rejects", async () => {
    const user = userEvent.setup();
    render(
      <FirstRunWizard
        {...props({
          onCheckProject: async () => {
            throw new Error("boom");
          },
        })}
      />,
    );
    await goToProject(user);
    await user.type(screen.getByTestId("first-run-folder"), "C:/repo");
    await user.click(screen.getByTestId("wizard-check"));
    expect(await screen.findByTestId("wizard-check-error")).toHaveTextContent(
      "Could not check this folder.",
    );
    expect(screen.getByTestId("wizard-next")).toBeDisabled();
  });
});

describe("c127_enter_checks_and_empty_field", () => {
  it("checks on Enter and ignores an empty field", async () => {
    const user = userEvent.setup();
    const onCheckProject = vi.fn(async () => ({
      ok: true as const,
      root: "C:/repo",
      name: "repo",
      branch: "main",
    }));
    render(<FirstRunWizard {...props({ onCheckProject })} />);
    await goToProject(user);

    expect(screen.getByTestId("wizard-check")).toBeDisabled();
    await user.click(screen.getByTestId("first-run-folder"));
    await user.keyboard("{Enter}");
    expect(onCheckProject).not.toHaveBeenCalled();

    await user.type(screen.getByTestId("first-run-folder"), "C:/repo");
    await user.keyboard("{Enter}");
    expect(await screen.findByTestId("wizard-check-result")).toHaveTextContent(
      "Found repo on branch main",
    );
    expect(onCheckProject).toHaveBeenCalledTimes(1);
  });
});

describe("c127_stale_result_disables_next", () => {
  it("clears a previous check when the folder text changes", async () => {
    const user = userEvent.setup();
    render(<FirstRunWizard {...props()} />);
    await goToProject(user);
    await checkOk(user);
    expect(screen.getByTestId("wizard-next")).toBeEnabled();

    await user.type(screen.getByTestId("first-run-folder"), "/more");
    expect(screen.queryByTestId("wizard-check-result")).not.toBeInTheDocument();
    expect(screen.getByTestId("wizard-next")).toBeDisabled();
  });
});

describe("c127_skip_project", () => {
  it("skips the project step and finishes with no project", async () => {
    const user = userEvent.setup();
    const onFinish = vi.fn();
    render(<FirstRunWizard {...props({ onFinish })} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    expect(screen.getByTestId("wizard-heading")).toHaveTextContent("Your agents");
    await user.click(screen.getByTestId("wizard-next"));
    expect(
      screen.getByText("You can connect a project later from the Projects menu."),
    ).toBeInTheDocument();
    await user.click(screen.getByTestId("wizard-finish"));
    expect(onFinish).toHaveBeenCalledWith({});
  });
});

describe("c127_agents_rows_and_hints", () => {
  it("lists agents with install state, version and missing-agent hints", async () => {
    const user = userEvent.setup();
    render(<FirstRunWizard {...props()} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));

    const rows = await screen.findAllByTestId("first-run-agent");
    expect(rows).toHaveLength(3);
    expect(rows[0]).toHaveAttribute("data-agent-id", "claude-code");
    expect(rows[0]).toHaveAttribute("data-installed", "true");
    expect(rows[0]).toHaveTextContent("Claude Code");
    expect(rows[0]).toHaveTextContent("Installed (1.0.0)");
    expect(rows[1]).toHaveAttribute("data-installed", "false");
    expect(rows[1]).toHaveTextContent("Not found");
    expect(rows[1]).toHaveTextContent(
      "Install Grok Build, then run grok once to log in.",
    );
    expect(rows[2]).toHaveTextContent("Installed");
    expect(screen.getByTestId("wizard-next")).toBeEnabled();
  });
});

describe("c127_agents_called_on_each_entry", () => {
  it("detects agents each time the agents step is entered and on Check again", async () => {
    const user = userEvent.setup();
    const onDetectAgents = vi.fn(async () => INSTALLED);
    render(<FirstRunWizard {...props({ onDetectAgents })} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    await waitFor(() => expect(onDetectAgents).toHaveBeenCalledTimes(1));

    await user.click(screen.getByTestId("wizard-recheck"));
    await waitFor(() => expect(onDetectAgents).toHaveBeenCalledTimes(2));

    await user.click(screen.getByTestId("wizard-back"));
    await user.click(screen.getByTestId("wizard-skip"));
    await waitFor(() => expect(onDetectAgents).toHaveBeenCalledTimes(3));
  });
});

describe("c127_agents_rejected", () => {
  it("shows Could not check for agents when detection rejects", async () => {
    const user = userEvent.setup();
    render(
      <FirstRunWizard
        {...props({
          onDetectAgents: async () => {
            throw new Error("no");
          },
        })}
      />,
    );
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Could not check for agents.",
    );
  });
});

describe("c127_none_installed", () => {
  it("shows the empty agents message when none are installed", async () => {
    const user = userEvent.setup();
    render(
      <FirstRunWizard
        {...props({
          onDetectAgents: async () => [
            { id: "claude-code", name: "Claude Code", installed: false },
          ],
        })}
      />,
    );
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    expect(
      await screen.findByText(
        "No agents found. You can still use demo mode, and connect agents later.",
      ),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Install Claude Code, then run claude once to log in."),
    ).toBeInTheDocument();
  });
});

describe("c127_finish_with_and_without_project", () => {
  it("finishes with the checked root or with no project", async () => {
    const user = userEvent.setup();
    const onFinish = vi.fn();
    const { unmount } = render(<FirstRunWizard {...props({ onFinish })} />);
    await goToProject(user);
    await checkOk(user);
    await user.click(screen.getByTestId("wizard-next"));
    await user.click(screen.getByTestId("wizard-next"));
    expect(screen.getByText("Colmena will open repo.")).toBeInTheDocument();
    await user.click(screen.getByTestId("wizard-finish"));
    expect(onFinish).toHaveBeenCalledWith({ project: "C:/repo" });
    unmount();

    const onFinishSkip = vi.fn();
    render(<FirstRunWizard {...props({ onFinish: onFinishSkip })} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    await user.click(screen.getByTestId("wizard-next"));
    await user.click(screen.getByTestId("wizard-finish"));
    expect(onFinishSkip).toHaveBeenCalledWith({});
  });
});

describe("c127_once_only", () => {
  it("calls onTryDemo and onFinish only once", async () => {
    const user = userEvent.setup();
    const onTryDemo = vi.fn();
    const { unmount } = render(<FirstRunWizard {...props({ onTryDemo })} />);
    await user.click(screen.getByTestId("wizard-demo"));
    await user.click(screen.getByTestId("wizard-demo"));
    expect(onTryDemo).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("wizard-demo")).toBeDisabled();
    unmount();

    const onFinish = vi.fn();
    render(<FirstRunWizard {...props({ onFinish })} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    await user.click(screen.getByTestId("wizard-next"));
    await user.click(screen.getByTestId("wizard-finish"));
    await user.click(screen.getByTestId("wizard-finish"));
    expect(onFinish).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("wizard-finish")).toBeDisabled();
  });
});

describe("c127_error_prop", () => {
  it("shows the error and enables the finish button again after a new error", async () => {
    const user = userEvent.setup();
    const onFinish = vi.fn();
    const { rerender } = render(<FirstRunWizard {...props({ onFinish })} />);
    await goToProject(user);
    await user.click(screen.getByTestId("wizard-skip"));
    await user.click(screen.getByTestId("wizard-next"));
    await user.click(screen.getByTestId("wizard-finish"));
    expect(screen.getByTestId("wizard-finish")).toBeDisabled();

    rerender(
      <FirstRunWizard
        {...props({ onFinish, error: "Could not save your choice. Try again." })}
      />,
    );
    expect(screen.getByTestId("wizard-error")).toHaveAttribute("role", "alert");
    expect(screen.getByTestId("wizard-error")).toHaveTextContent(
      "Could not save your choice. Try again.",
    );
    expect(screen.getByTestId("wizard-finish")).toBeEnabled();
    await user.click(screen.getByTestId("wizard-finish"));
    expect(onFinish).toHaveBeenCalledTimes(2);
  });
});

describe("c127_text_is_plain", () => {
  it("renders a project name and an error as plain text", async () => {
    const user = userEvent.setup();
    const malicious = "<script>alert(1)</script><b>x</b>";
    const { container } = render(
      <FirstRunWizard
        {...props({
          error: malicious,
          onCheckProject: async () => ({
            ok: true,
            root: "C:/repo",
            name: malicious,
          }),
        })}
      />,
    );
    await goToProject(user);
    await user.type(screen.getByTestId("first-run-folder"), "C:/repo");
    await user.click(screen.getByTestId("wizard-check"));
    expect(await screen.findByTestId("wizard-check-result")).toHaveTextContent(
      `Found ${malicious}`,
    );
    expect(screen.getByTestId("wizard-error")).toHaveTextContent(malicious);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});
