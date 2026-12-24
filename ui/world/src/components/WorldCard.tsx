import { useEffect, useId, useRef, type KeyboardEvent } from "react";
import { activityLabel, agentKindLabel } from "../model/labels.ts";
import type { WorldAgent } from "../model/types.ts";
import "./WorldCard.css";

export type WorldCardProps = {
  agent: WorldAgent;
  criteria: readonly string[];
  onOpenInOffice: (id: string) => void;
  onClose: () => void;
};

export function WorldCard({
  agent,
  criteria,
  onOpenInOffice,
  onClose,
}: WorldCardProps) {
  const titleId = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const returnFocusRef = useRef<Element | null>(null);

  useEffect(() => {
    if (returnFocusRef.current === null) {
      returnFocusRef.current = document.activeElement;
    }
    headingRef.current?.focus();
  }, [agent.id]);

  function closeAndRestoreFocus() {
    onClose();
    const previous = returnFocusRef.current;
    if (previous instanceof HTMLElement && document.contains(previous)) {
      previous.focus();
    }
  }

  function onKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      closeAndRestoreFocus();
    }
  }

  return (
    <div
      className="colmena-world-card"
      data-testid="world-card"
      role="dialog"
      aria-modal="false"
      aria-labelledby={titleId}
      onKeyDown={onKeyDown}
    >
      <h2
        id={titleId}
        ref={headingRef}
        className="colmena-world-card-title"
        tabIndex={-1}
      >
        {agent.name}
      </h2>

      <dl className="colmena-world-card-details">
        <div className="colmena-world-card-detail">
          <dt>Kind</dt>
          <dd>{agentKindLabel(agent.kind)}</dd>
        </div>
        <div className="colmena-world-card-detail">
          <dt>Activity</dt>
          <dd>{activityLabel(agent.activity)}</dd>
        </div>
        {agent.task ? (
          <div className="colmena-world-card-detail">
            <dt>Task</dt>
            <dd>{agent.task}</dd>
          </div>
        ) : null}
        {agent.branch ? (
          <div className="colmena-world-card-detail">
            <dt>Branch</dt>
            <dd>{agent.branch}</dd>
          </div>
        ) : null}
        {agent.lastText.length > 0 ? (
          <div className="colmena-world-card-detail">
            <dt>Last action</dt>
            <dd>{agent.lastText}</dd>
          </div>
        ) : null}
      </dl>

      {criteria.length > 0 ? (
        <ul className="colmena-world-card-criteria">
          {criteria.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
      ) : (
        <p className="colmena-world-card-no-criteria">No criteria yet.</p>
      )}

      <div className="colmena-world-card-actions">
        <button
          type="button"
          className="colmena-world-card-btn"
          onClick={() => onOpenInOffice(agent.id)}
        >
          Open in office
        </button>
        <button
          type="button"
          className="colmena-world-card-btn"
          onClick={closeAndRestoreFocus}
        >
          Close
        </button>
      </div>
    </div>
  );
}