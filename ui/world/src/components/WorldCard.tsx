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
  void agent;
  void criteria;
  void onOpenInOffice;
  void onClose;

  return (
    <div className="colmena-world-card" data-testid="world-card" />
  );
}