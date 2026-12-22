import type { Flight, WorldLayout } from "../model/types.ts";
import { Building } from "./Building.tsx";
import { Character } from "./Character.tsx";
import { Envelope } from "./Envelope.tsx";

export type WorldSceneProps = {
  layout: WorldLayout;
  flights: readonly Flight[];
  selectedId?: string;
  onSelect: (id: string) => void;
  reducedMotion: boolean;
};

export function WorldScene({
  layout,
  flights,
  selectedId,
  onSelect,
  reducedMotion,
}: WorldSceneProps) {
  return (
    <>
      <ambientLight intensity={0.6} />
      <directionalLight position={[10, 15, 5]} intensity={0.85} />
      <Building layout={layout} />
      {layout.agents.map((placed) => (
        <Character
          key={placed.id}
          placed={placed}
          selected={placed.id === selectedId}
          onSelect={onSelect}
          reducedMotion={reducedMotion}
        />
      ))}
      {flights.map((flight) => (
        <Envelope key={flight.messageId} flight={flight} />
      ))}
    </>
  );
}