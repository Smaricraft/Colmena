import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { SpecPanel } from "../src/components/SpecPanel.tsx";
import type { SpecReportView } from "../src/model/spec.ts";

function baseReport(overrides?: Partial<SpecReportView>): SpecReportView {
  return {
    root: "/workspace/repo",
    features: [
      {
        id: "009",
        slug: "office-2d",
        title: "2D office",
        criteria: [
          {
            id: "C-91",
            title: "The package",
            task: "T1",
            manual_reason: null,
            light: "green",
            tests: [
              {
                name: "c91_package_exports",
                file: "tests/c91.test.ts",
                line: 10,
                ignored: false,
                outcome: "passed",
              },
            ],
          },
          {
            id: "C-92",
            title: "The view model",
            task: "T1",
            manual_reason: null,
            light: "red",
            tests: [],
          },
          {
            id: "C-114",
            title: null,
            task: "T6",
            manual_reason: "Run on laptop",
            light: "manual",
            tests: [],
          },
        ],
      },
    ],
    problems: 0,
    unknown: 0,
    skipped: 0,
    results_files: 1,
    summary: {
      green: 1,
      red: 1,
      yellow: 0,
      grey: 0,
      manual: 1,
    },
    ...overrides,
  };
}

const defaultProps = {
  root: "/workspace/repo",
  loading: false,
  onRootChange: () => {},
  onLoad: () => {},
  onRefresh: () => {},
};

describe("c116_states", () => {
  it("shows loading, error and empty states in precedence order", () => {
    const { rerender } = render(
      <SpecPanel {...defaultProps} loading={true} report={baseReport()} />,
    );
    expect(screen.getByText("Reading specs…")).toBeInTheDocument();
    expect(screen.getByTestId("spec-load")).toBeDisabled();
    expect(screen.getByTestId("spec-refresh")).toBeDisabled();
    expect(screen.getByTestId("spec-summary")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    rerender(
      <SpecPanel
        {...defaultProps}
        loading={true}
        error="Disk full"
        report={baseReport()}
      />,
    );
    expect(screen.getByText("Reading specs…")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    rerender(
      <SpecPanel
        {...defaultProps}
        loading={false}
        error="Disk full"
        report={baseReport()}
      />,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Disk full");
    expect(screen.getByTestId("spec-summary")).toBeInTheDocument();

    rerender(<SpecPanel {...defaultProps} loading={false} />);
    expect(
      screen.getByText("Choose a repository folder to see its specs."),
    ).toBeInTheDocument();
  });
});

describe("c116_rows_and_lights", () => {
  it("renders criterion rows with light attributes", () => {
    render(<SpecPanel {...defaultProps} report={baseReport()} />);
    const rows = screen.getAllByTestId("spec-criterion");
    expect(rows).toHaveLength(3);
    expect(rows[0]).toHaveAttribute("data-criterion-id", "C-91");
    expect(rows[0]).toHaveAttribute("data-light", "green");
    expect(screen.getByTestId("spec-feature")).toHaveAttribute(
      "data-feature-id",
      "009",
    );
    expect(screen.getByText("Folder: /workspace/repo")).toBeInTheDocument();
    expect(screen.getByTestId("spec-summary")).toHaveTextContent(
      "1 passing, 1 failing, 0 no result yet, 0 no test, 1 checked by hand",
    );
  });
});

describe("c116_light_has_text_label", () => {
  it("shows a visible text label beside each light dot", () => {
    render(<SpecPanel {...defaultProps} report={baseReport()} />);
    const rows = screen.getAllByTestId("spec-criterion");
    expect(within(rows[0]).getByText("Passing")).toBeInTheDocument();
    expect(within(rows[1]).getByText("Failing")).toBeInTheDocument();
    expect(within(rows[2]).getByText("Checked by hand")).toBeInTheDocument();
    expect(
      document.querySelectorAll('[aria-hidden="true"].colmena-office-spec-light-dot')
        .length,
    ).toBeGreaterThanOrEqual(3);
  });
});

describe("c116_no_results_note", () => {
  it("shows the no-results note when results_files is zero", () => {
    render(
      <SpecPanel
        {...defaultProps}
        report={baseReport({ results_files: 0 })}
      />,
    );
    expect(
      screen.getByText(
        "No test results yet. Put JUnit XML (.xml) or cargo test output (.txt) files in .colmena/results/ in the repository, then press Refresh.",
      ),
    ).toBeInTheDocument();
  });

  it("shows the problems line when counts are above zero", () => {
    render(
      <SpecPanel
        {...defaultProps}
        report={baseReport({
          problems: 2,
          unknown: 1,
          skipped: 3,
        })}
      />,
    );
    expect(screen.getByTestId("spec-problems")).toHaveTextContent(
      "2 spec problems, 1 unknown criterion ids in tests, 3 files skipped",
    );
  });
});

describe("c116_expand_tests", () => {
  it("lists linked tests when the criterion row is expanded", async () => {
    const user = userEvent.setup();
    render(<SpecPanel {...defaultProps} report={baseReport()} />);
    const row = screen
      .getAllByTestId("spec-criterion")
      .find((el) => el.getAttribute("data-criterion-id") === "C-91");
    expect(row).toBeDefined();
    await user.click(within(row!).getByRole("button", { name: "Tests" }));
    expect(screen.getByText(/c91_package_exports/)).toBeInTheDocument();
    expect(screen.getByText(/tests\/c91\.test\.ts:10/)).toBeInTheDocument();
    expect(screen.getByText(/passed/)).toBeInTheDocument();
  });
});

describe("c116_filters", () => {
  it("filters criteria by light and toggles aria-pressed", async () => {
    const user = userEvent.setup();
    render(<SpecPanel {...defaultProps} report={baseReport()} />);
    const failing = screen.getByRole("button", { name: "Failing" });
    expect(screen.getByRole("button", { name: "All" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await user.click(failing);
    expect(failing).toHaveAttribute("aria-pressed", "true");
    expect(screen.getAllByTestId("spec-criterion")).toHaveLength(1);
    expect(screen.getByTestId("spec-criterion")).toHaveAttribute(
      "data-light",
      "red",
    );
  });
});

describe("c116_load_and_refresh", () => {
  it("calls onLoad from the button and Enter, and onRefresh from Refresh", async () => {
    const user = userEvent.setup();
    const onLoad = vi.fn();
    const onRefresh = vi.fn();
    render(
      <SpecPanel
        {...defaultProps}
        report={baseReport()}
        onLoad={onLoad}
        onRefresh={onRefresh}
      />,
    );
    await user.click(screen.getByTestId("spec-load"));
    const field = screen.getByTestId("spec-root");
    await user.click(field);
    await user.keyboard("{Enter}");
    await user.click(screen.getByTestId("spec-refresh"));
    expect(onLoad).toHaveBeenCalledTimes(2);
    expect(onRefresh).toHaveBeenCalledTimes(1);
  });
});

describe("c116_text_is_plain", () => {
  it("renders malicious criterion text without HTML elements", () => {
    const malicious = '<script>alert(1)</script><b>x</b>';
    const report = baseReport({
      features: [
        {
          id: "999",
          slug: "x",
          title: malicious,
          criteria: [
            {
              id: "C-99",
              title: malicious,
              task: malicious,
              manual_reason: null,
              light: "grey",
              tests: [
                {
                  name: malicious,
                  file: "x.ts",
                  line: 1,
                  ignored: false,
                  outcome: null,
                },
              ],
            },
          ],
        },
      ],
      summary: { green: 0, yellow: 0, red: 0, grey: 1, manual: 0 },
    });
    const { container } = render(
      <SpecPanel {...defaultProps} report={report} />,
    );
    expect(screen.getAllByText(malicious).length).toBeGreaterThanOrEqual(2);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector("b")).toBeNull();
  });
});
