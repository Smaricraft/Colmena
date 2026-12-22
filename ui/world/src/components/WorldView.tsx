import type { WorldAgent, WorldMessage } from "../model/types.ts";
import "./WorldView.css";

export type WorldViewProps = {
  projectName: string;
  agents: readonly WorldAgent[];
  messages: readonly WorldMessage[];
  criteria?: Record<string, string[]>;
  selectedId?: string;
  onSelect: (id?: string) => void;
  onOpenInOffice: (id: string) => void;
  debug?: boolean;
};

export function WorldView({
  projectName,
  agents,
  messages,
  criteria,
  selectedId,
  onSelect,
  onOpenInOffice,
  debug,
}: WorldViewProps) {
  void projectName;
  void agents;
  void messages;
  void criteria;
  void selectedId;
  void onSelect;
  void onOpenInOffice;
  void debug;

  return (
    <div className="colmena-world-view" data-testid="world-view-placeholder" />
  );
}