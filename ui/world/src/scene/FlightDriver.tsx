import { useFrame } from "@react-three/fiber";
import { useRef, useState } from "react";
import { envelopeFlights } from "../model/flights.ts";
import type { Flight, SeenMessage, WorldLayout } from "../model/types.ts";
import { WorldScene } from "./WorldScene.tsx";

export type FlightDriverProps = {
  seen: readonly SeenMessage[];
  layout: WorldLayout;
  reducedMotion: boolean;
  selectedId?: string;
  onSelect: (id: string) => void;
};

export function FlightDriver({
  seen,
  layout,
  reducedMotion,
  selectedId,
  onSelect,
}: FlightDriverProps) {
  const [flights, setFlights] = useState<readonly Flight[]>([]);
  const lastKey = useRef("");

  useFrame(() => {
    if (reducedMotion) {
      if (flights.length > 0) {
        setFlights([]);
      }
      return;
    }
    const result = envelopeFlights(seen, layout.agents, Date.now());
    const key = result.flights.map((f) => f.messageId).join(",");
    if (key !== lastKey.current) {
      lastKey.current = key;
      setFlights(result.flights);
    }
  });

  return (
    <WorldScene
      layout={layout}
      flights={flights}
      selectedId={selectedId}
      onSelect={onSelect}
      reducedMotion={reducedMotion}
    />
  );
}