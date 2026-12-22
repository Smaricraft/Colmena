import { useState, type KeyboardEvent } from "react";
import {
  criterionMatchesFilter,
  formatSpecSummary,
  lightTextLabel,
  outcomeText,
  summarizeFeature,
  type SpecFilter,
  type SpecReportView,
} from "../model/spec.ts";
import "./SpecPanel.css";

export type SpecPanelProps = {
  report?: SpecReportView;
  loading: boolean;
  error?: string;
  root: string;
  onRootChange: (root: string) => void;
  onLoad: () => void;
  onRefresh: () => void;
};

const FILTERS: Array<{ id: SpecFilter; label: string }> = [
  { id: "all", label: "All" },
  { id: "red", label: "Failing" },
  { id: "grey", label: "No test" },
  { id: "yellow", label: "No result yet" },
  { id: "green", label: "Passing" },
  { id: "manual", label: "Checked by hand" },
];

const NO_RESULTS_NOTE =
  "No test results yet. Put JUnit XML (.xml) or cargo test output (.txt) files in .colmena/results/ in the repository, then press Refresh.";

function formatProblems(report: SpecReportView): string {
  return `${report.problems} spec problems, ${report.unknown} unknown criterion ids in tests, ${report.skipped} files skipped`;
}

export function SpecPanel({
  report,
  loading,
  error,
  root,
  onRootChange,
  onLoad,
  onRefresh,
}: SpecPanelProps) {
  const [filter, setFilter] = useState<SpecFilter>("all");
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());

  function onRootKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.key === "Enter") {
      event.preventDefault();
      onLoad();
    }
  }

  function toggleExpanded(id: string) {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  }

  const showEmptyPrompt = !loading && !error && !report;

  return (
    <div className="colmena-office-spec-panel">
      <div className="colmena-office-spec-root-row">
        <label
          className="colmena-office-spec-root-label"
          htmlFor="colmena-office-spec-root-input"
        >
          Repository folder
        </label>
        <input
          id="colmena-office-spec-root-input"
          className="colmena-office-spec-root-input"
          data-testid="spec-root"
          value={root}
          onChange={(e) => onRootChange(e.target.value)}
          onKeyDown={onRootKeyDown}
        />
        <button
          type="button"
          className="colmena-office-spec-btn"
          data-testid="spec-load"
          disabled={loading}
          onClick={onLoad}
        >
          Load
        </button>
      </div>

      {loading ? (
        <p className="colmena-office-spec-status">Reading specs…</p>
      ) : null}

      {!loading && error ? (
        <div className="colmena-office-spec-status" role="alert">
          {error}
        </div>
      ) : null}

      {showEmptyPrompt ? (
        <p className="colmena-office-spec-status">
          Choose a repository folder to see its specs.
        </p>
      ) : null}

      {report ? (
        <>
          <p className="colmena-office-spec-summary" data-testid="spec-summary">
            {formatSpecSummary(report.summary)}
          </p>
          <p className="colmena-office-spec-folder">Folder: {report.root}</p>

          {report.results_files === 0 ? (
            <p className="colmena-office-spec-note">{NO_RESULTS_NOTE}</p>
          ) : null}

          <button
            type="button"
            className="colmena-office-spec-btn"
            data-testid="spec-refresh"
            disabled={loading}
            onClick={onRefresh}
          >
            Refresh
          </button>

          {report.problems > 0 || report.unknown > 0 || report.skipped > 0 ? (
            <p className="colmena-office-spec-problems" data-testid="spec-problems">
              {formatProblems(report)}
            </p>
          ) : null}

          <div className="colmena-office-spec-filters" role="group" aria-label="Filter criteria">
            {FILTERS.map(({ id, label }) => (
              <button
                key={id}
                type="button"
                className="colmena-office-spec-filter-btn"
                aria-pressed={filter === id ? "true" : "false"}
                onClick={() => setFilter(id)}
              >
                {label}
              </button>
            ))}
          </div>

          {report.features.map((feature) => {
            const visibleCriteria = feature.criteria.filter((c) =>
              criterionMatchesFilter(c.light, filter),
            );
            if (filter !== "all" && visibleCriteria.length === 0) {
              return null;
            }
            const featureCounts = summarizeFeature(feature);
            return (
              <details
                key={feature.id}
                className="colmena-office-spec-feature"
                data-testid="spec-feature"
                data-feature-id={feature.id}
                open
              >
                <summary>
                  {feature.id} {feature.title}{" "}
                  {formatSpecSummary(featureCounts)}
                </summary>
                {visibleCriteria.map((criterion) => {
                  const isOpen = expanded.has(criterion.id);
                  return (
                    <div
                      key={criterion.id}
                      className="colmena-office-spec-criterion"
                      data-testid="spec-criterion"
                      data-criterion-id={criterion.id}
                      data-light={criterion.light}
                    >
                      <div className="colmena-office-spec-criterion-head">
                        <span
                          className={`colmena-office-spec-light-dot colmena-office-spec-light-dot--${criterion.light}`}
                          aria-hidden="true"
                        />
                        <span>{lightTextLabel(criterion.light)}</span>
                        <span>{criterion.id}</span>
                        {criterion.title ? <span>{criterion.title}</span> : null}
                        {criterion.task ? <span>{criterion.task}</span> : null}
                        {criterion.manual_reason ? (
                          <span>{criterion.manual_reason}</span>
                        ) : null}
                        <button
                          type="button"
                          aria-expanded={isOpen}
                          onClick={() => toggleExpanded(criterion.id)}
                        >
                          Tests
                        </button>
                      </div>
                      {isOpen ? (
                        <ul className="colmena-office-spec-tests">
                          {criterion.tests.map((test) => (
                            <li
                              key={`${test.file}:${test.line}:${test.name}`}
                              className="colmena-office-spec-test-item"
                            >
                              {test.name} — {test.file}:{test.line} —{" "}
                              {outcomeText(test.outcome)}
                              {test.ignored ? " — ignored" : ""}
                            </li>
                          ))}
                        </ul>
                      ) : null}
                    </div>
                  );
                })}
              </details>
            );
          })}
        </>
      ) : null}
    </div>
  );
}