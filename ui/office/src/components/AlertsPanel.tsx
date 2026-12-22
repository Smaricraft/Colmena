import { alertText, type Alert } from "../model/alerts.ts";
import { formatLocalHHMM } from "./time-format.ts";
import "./AlertsPanel.css";

export type AlertsPanelProps = {
  alerts: Alert[];
  agentName: (id: string) => string;
  onSelectAgent: (id: string) => void;
  onSelectMessage: (id: string) => void;
  onDismiss: (alertId: string) => void;
  proofDisabledReason?: string;
};

const EMPTY_TEXT =
  "No alerts. Colmena warns you here when an order waits too long, two agents loop, or work is delivered without proof.";

const KIND_LABEL: Record<Alert["kind"], string> = {
  unanswered_order: "Unanswered order",
  loop: "Loop",
  delivery_without_proof: "Delivery without proof",
};

export function AlertsPanel({
  alerts,
  agentName,
  onSelectAgent,
  onSelectMessage,
  onDismiss,
  proofDisabledReason,
}: AlertsPanelProps) {
  return (
    <div className="colmena-office-alerts-wrap">
      {proofDisabledReason ? (
        <p className="colmena-office-alerts-note">{proofDisabledReason}</p>
      ) : null}
      <ul className="colmena-office-alerts-panel" data-testid="alerts-panel">
        {alerts.length === 0 ? (
          <li className="colmena-office-alerts-empty">{EMPTY_TEXT}</li>
        ) : (
          alerts.map((alert) => (
            <li
              key={alert.id}
              className="colmena-office-alert"
              data-testid="alert"
              data-alert-id={alert.id}
              data-kind={alert.kind}
            >
              <div className="colmena-office-alert-head">
                <span className="colmena-office-alert-kind">
                  {KIND_LABEL[alert.kind]}
                </span>
                <span className="colmena-office-alert-time">
                  {formatLocalHHMM(alert.time)}
                </span>
              </div>
              <p className="colmena-office-alert-text">
                {alertText(alert, agentName)}
              </p>
              <div className="colmena-office-alert-actions">
                {alert.agents.map((agentId, index) => (
                  <button
                    key={`${index}:${agentId}`}
                    type="button"
                    className="colmena-office-alert-btn"
                    onClick={() => onSelectAgent(agentId)}
                  >
                    Go to {agentName(agentId)}
                  </button>
                ))}
                <button
                  type="button"
                  className="colmena-office-alert-btn"
                  onClick={() => onSelectMessage(alert.messageId)}
                >
                  Show message
                </button>
                <button
                  type="button"
                  className="colmena-office-alert-btn"
                  onClick={() => onDismiss(alert.id)}
                >
                  Dismiss
                </button>
              </div>
            </li>
          ))
        )}
      </ul>
    </div>
  );
}
