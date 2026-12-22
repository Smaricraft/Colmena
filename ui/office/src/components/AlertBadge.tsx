import "./AlertBadge.css";

export type AlertBadgeProps = {
  count: number;
  onClick: () => void;
};

export function AlertBadge({ count, onClick }: AlertBadgeProps) {
  return (
    <button
      type="button"
      className="colmena-office-alert-badge"
      data-testid="alert-badge"
      aria-label={`${count} alerts`}
      onClick={onClick}
    >
      Alerts
      {count === 0 ? null : (
        <span className="colmena-office-alert-badge-count">{count}</span>
      )}
    </button>
  );
}
