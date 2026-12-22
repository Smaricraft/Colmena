import { useMemo, useState } from "react";
import {
  AgentPanel,
  AgentRoster,
  AlertsPanel,
  buildOrderTree,
  buildRoster,
  ChatPanel,
  DEFAULT_ALERT_SETTINGS,
  detectAlerts,
  DiffView,
  OfficeShell,
  OrderTree,
  SpecPanel,
  TimelinePanel,
  type RosterAgent,
} from "@colmena/office";
import {
  buildSampleEvents,
  buildSampleMessages,
  SAMPLE_DIFF_FILES,
  SAMPLE_DIFF_TEXT,
  SAMPLE_SPEC_REPORT,
  SAMPLE_UNTRACKED,
  sampleAgentName,
} from "./sample-office.ts";

export type PreviewOfficeTabProps = {
  selectedId?: string;
  onSelectAgent: (id: string) => void;
};

export function PreviewOfficeTab({
  selectedId,
  onSelectAgent,
}: PreviewOfficeTabProps) {
  const [now] = useState(() => Date.now());
  const [dismissed, setDismissed] = useState<ReadonlySet<string>>(
    () => new Set(),
  );

  const events = useMemo(() => buildSampleEvents(now), [now]);
  const messages = useMemo(() => buildSampleMessages(now), [now]);
  const { agents } = useMemo(() => buildRoster(events, now), [events, now]);
  const orderTree = useMemo(
    () => buildOrderTree(messages, now),
    [messages, now],
  );
  const alerts = useMemo(() => {
    return detectAlerts({
      tree: orderTree.roots,
      now,
      settings: DEFAULT_ALERT_SETTINGS,
    }).filter((alert) => !dismissed.has(alert.id));
  }, [dismissed, now, orderTree.roots]);

  const selectedAgent: RosterAgent | undefined = agents.find(
    (agent) => agent.id === selectedId,
  );

  return (
    <OfficeShell
      tasks={
        <>
          <AgentRoster
            agents={agents}
            selectedId={selectedId}
            onSelect={onSelectAgent}
            now={now}
          />
          <TimelinePanel
            agents={agents}
            events={events}
            messages={messages}
            onSelectAgent={onSelectAgent}
          />
        </>
      }
      agent={
        <AgentPanel
          agent={selectedAgent}
          events={events}
          chat={
            <ChatPanel
              turns={[
                {
                  id: "t1",
                  prompt: "Summarise the preview criteria.",
                  reply: "C-170 through C-173 cover the shell and sample data.",
                },
                {
                  id: "t2",
                  prompt: "Is this connected to the core?",
                  reply: "No. Sample data only.",
                },
              ]}
              busy={false}
              onSend={() => {}}
              onCancel={() => {}}
              disabledReason="Chat is not connected in the preview."
            />
          }
          diff={
            <DiffView
              files={[...SAMPLE_DIFF_FILES]}
              text={SAMPLE_DIFF_TEXT}
              untracked={[...SAMPLE_UNTRACKED]}
              truncated={false}
              onRefresh={() => {}}
            />
          }
        />
      }
      communications={
        <>
          <OrderTree
            roots={orderTree.roots}
            agentName={sampleAgentName}
            onSelectMessage={() => {}}
          />
          <AlertsPanel
            alerts={alerts}
            agentName={sampleAgentName}
            onSelectAgent={onSelectAgent}
            onSelectMessage={() => {}}
            onDismiss={(alertId) => {
              setDismissed((prev) => new Set([...prev, alertId]));
            }}
          />
        </>
      }
      spec={
        <SpecPanel
          report={SAMPLE_SPEC_REPORT}
          loading={false}
          root="/workspace/colmena"
          onRootChange={() => {}}
          onLoad={() => {}}
          onRefresh={() => {}}
        />
      }
    />
  );
}