import type { WorldAgent, WorldLayout, WorldMessage } from "../model/types.ts";
import "./AgentList.css";

export type AgentListProps = {
  layout: WorldLayout;
  agents: readonly WorldAgent[];
  messages: readonly WorldMessage[];
  now: number;
  selectedId?: string;
  onSelect: (id: string) => void;
};

export function AgentList({
  layout,
  agents,
  messages,
  now,
  selectedId,
  onSelect,
}: AgentListProps) {
  void layout;
  void agents;
  void messages;
  void now;
  void selectedId;
  void onSelect;

  return (
    <div
      className="colmena-world-agent-list"
      data-testid="world-agent-list"
    />
  );
}