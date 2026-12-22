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
  const now = Date.now();
  const { agents, messages } = makeSampleWorld(12, now);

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