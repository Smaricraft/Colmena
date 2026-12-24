export type SpecLight = "green" | "yellow" | "red" | "grey" | "manual";

export type SpecOutcome = "passed" | "failed" | "skipped";

export type SpecLinkedTest = {
  name: string;
  file: string;
  line: number;
  ignored: boolean;
  outcome: SpecOutcome | null;
};

export type SpecCriterion = {
  id: string;
  title: string | null;
  task: string | null;
  manual_reason: string | null;
  light: SpecLight;
  tests: SpecLinkedTest[];
};

export type SpecFeature = {
  id: string;
  slug: string;
  title: string;
  criteria: SpecCriterion[];
};

export type SpecReportView = {
  root: string;
  features: SpecFeature[];
  problems: number;
  unknown: number;
  skipped: number;
  results_files: number;
  summary: {
    green: number;
    yellow: number;
    red: number;
    grey: number;
    manual: number;
  };
};

export type SpecSummaryCounts = SpecReportView["summary"];

export function formatSpecSummary(counts: SpecSummaryCounts): string {
  return `${counts.green} passing, ${counts.red} failing, ${counts.yellow} no result yet, ${counts.grey} no test, ${counts.manual} checked by hand`;
}

export function lightTextLabel(light: SpecLight): string {
  switch (light) {
    case "green":
      return "Passing";
    case "yellow":
      return "No result yet";
    case "red":
      return "Failing";
    case "grey":
      return "No test";
    case "manual":
      return "Checked by hand";
  }
}

export function outcomeText(outcome: SpecOutcome | null): string {
  if (outcome === null) {
    return "no result";
  }
  return outcome;
}

export function summarizeFeature(feature: SpecFeature): SpecSummaryCounts {
  const summary = { green: 0, yellow: 0, red: 0, grey: 0, manual: 0 };
  for (const criterion of feature.criteria) {
    summary[criterion.light] += 1;
  }
  return summary;
}

export type SpecFilter = "all" | SpecLight;

export function criterionMatchesFilter(
  light: SpecLight,
  filter: SpecFilter,
): boolean {
  return filter === "all" || light === filter;
}