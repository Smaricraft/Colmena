const RFC3339_DATE_TIME =
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,9})?(Z|[+-]\d{2}:\d{2})$/;

export function parseTime(time: string): number | undefined {
  if (!RFC3339_DATE_TIME.test(time)) {
    return undefined;
  }
  const ms = Date.parse(time);
  if (Number.isNaN(ms)) {
    return undefined;
  }
  return ms;
}

export function relativeTime(then: number, now: number): string {
  const d = Math.floor((now - then) / 1000);
  if (d < 10) {
    return "just now";
  }
  if (d < 60) {
    return `${d}s ago`;
  }
  if (d < 3600) {
    return `${Math.floor(d / 60)}m ago`;
  }
  if (d < 86400) {
    return `${Math.floor(d / 3600)}h ago`;
  }
  return `${Math.floor(d / 86400)}d ago`;
}