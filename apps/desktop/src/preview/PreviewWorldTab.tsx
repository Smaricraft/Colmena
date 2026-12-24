import { useState } from "react";
import { makeSampleWorld, WorldView } from "@colmena/world";

export type PreviewWorldTabProps = {
  selectedId?: string;
  onSelect: (id?: string) => void;
  onOpenInOffice: (id: string) => void;
};

export function PreviewWorldTab({
  selectedId,
  onSelect,
  onOpenInOffice,
}: PreviewWorldTabProps) {
  const [{ agents, messages }] = useState(() =>
    makeSampleWorld(12, Date.now()),
  );

  return (
    <WorldView
      projectName="Sample project"
      agents={agents}
      messages={messages}
      selectedId={selectedId}
      onSelect={onSelect}
      onOpenInOffice={onOpenInOffice}
    />
  );
}