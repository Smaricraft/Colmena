export type {
  OfficeActivity,
  OfficeAgentKind,
  OfficeAgentRef,
  OfficeEvent,
  OfficeEventKind,
  OfficeMessage,
  OfficeMessageKind,
  OfficeStateGroup,
} from "./model/types.ts";

export {
  ACTIVITIES,
  AGENT_KINDS,
  EVENT_KINDS,
  MESSAGE_KINDS,
} from "./model/lists.ts";

export {
  activityLabel,
  agentKindLabel,
  GROUP_ORDER,
  stateGroup,
} from "./model/labels.ts";

export { parseTime, relativeTime } from "./model/time.ts";

export { buildRoster, type RosterAgent } from "./model/roster.ts";

export {
  layoutTimeline,
  type LayoutTimelineInput,
  type TimelineArrow,
  type TimelineLayout,
  type TimelineMark,
  type TimelineRow,
} from "./model/timeline.ts";

export { AgentPanel, type AgentPanelProps } from "./components/AgentPanel.tsx";
export { ChatPanel, type ChatPanelProps, type ChatTurn } from "./components/ChatPanel.tsx";
export { DiffView, type DiffFileSummary, type DiffViewProps } from "./components/DiffView.tsx";
export {
  parseUnifiedDiff,
  type DiffFileView,
  type DiffHunk,
  type DiffLine,
  type DiffLineKind,
} from "./model/diff.ts";
export { TerminalView, type TerminalViewProps } from "./components/TerminalView.tsx";
export { AgentRoster, type AgentRosterProps } from "./components/AgentRoster.tsx";
export { OfficeShell, type OfficeShellProps } from "./components/OfficeShell.tsx";
export { Timeline, type TimelineProps } from "./components/Timeline.tsx";
export {
  TimelinePanel,
  type TimelinePanelProps,
  type TimelineWindowLabel,
} from "./components/TimelinePanel.tsx";
export { SpecPanel, type SpecPanelProps } from "./components/SpecPanel.tsx";
export { OrderTree, type OrderTreeProps } from "./components/OrderTree.tsx";
export { AlertsPanel, type AlertsPanelProps } from "./components/AlertsPanel.tsx";
export { AlertBadge, type AlertBadgeProps } from "./components/AlertBadge.tsx";
export {
  FirstRunWizard,
  type AgentInfo,
  type FirstRunWizardProps,
  type ProjectCheck,
  type WizardMode,
} from "./components/FirstRunWizard.tsx";
export {
  DisconnectDialog,
  type DisconnectDialogProps,
  type DisconnectOptions,
  type DisconnectResult,
  type DisconnectTask,
} from "./components/DisconnectDialog.tsx";

export type {
  SpecCriterion,
  SpecFeature,
  SpecLight,
  SpecLinkedTest,
  SpecOutcome,
  SpecReportView,
} from "./model/spec.ts";
export {
  criterionMatchesFilter,
  formatSpecSummary,
  lightTextLabel,
  outcomeText,
  summarizeFeature,
  type SpecFilter,
  type SpecSummaryCounts,
} from "./model/spec.ts";

export {
  buildOrderTree,
  DEFAULT_ORDER_SETTINGS,
  isOverdue,
  type OrderNode,
  type OrderSettings,
  type OrderState,
} from "./model/orders.ts";

export {
  alertText,
  DEFAULT_ALERT_SETTINGS,
  detectAlerts,
  worstLight,
  type Alert,
  type AlertPart,
  type AlertSettings,
} from "./model/alerts.ts";

