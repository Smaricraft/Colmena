import type { ReactNode } from "react";
import "./office.css";

export type OfficeShellProps = {
  tasks?: ReactNode;
  agent?: ReactNode;
  communications?: ReactNode;
  spec?: ReactNode;
};

type PanelKey = "tasks" | "agent" | "communications" | "spec";

const PANELS: Array<{
  key: PanelKey;
  heading: string;
  headingId: string;
  testId: string;
}> = [
  {
    key: "tasks",
    heading: "Tasks",
    headingId: "colmena-office-heading-tasks",
    testId: "office-panel-tasks",
  },
  {
    key: "agent",
    heading: "Agent",
    headingId: "colmena-office-heading-agent",
    testId: "office-panel-agent",
  },
  {
    key: "communications",
    heading: "Communications",
    headingId: "colmena-office-heading-communications",
    testId: "office-panel-communications",
  },
  {
    key: "spec",
    heading: "Spec",
    headingId: "colmena-office-heading-spec",
    testId: "office-panel-spec",
  },
];

function panelContent(node: ReactNode | undefined): ReactNode {
  if (node === undefined || node === null) {
    return <p className="colmena-office-panel-empty">Nothing here yet.</p>;
  }
  return node;
}

export function OfficeShell({
  tasks,
  agent,
  communications,
  spec,
}: OfficeShellProps) {
  const content: Record<PanelKey, ReactNode | undefined> = {
    tasks,
    agent,
    communications,
    spec,
  };

  return (
    <div className="colmena-office colmena-office-shell">
      {PANELS.map(({ key, heading, headingId, testId }) => (
        <section
          key={key}
          className="colmena-office-panel"
          aria-labelledby={headingId}
          data-testid={testId}
        >
          <h2 className="colmena-office-panel-heading" id={headingId}>
            {heading}
          </h2>
          {panelContent(content[key])}
        </section>
      ))}
    </div>
  );
}