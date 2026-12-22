import "@react-three/fiber";
import type { Flight } from "../model/types.ts";

export type EnvelopeProps = {
  flight: Flight;
};

export function Envelope({ flight }: EnvelopeProps) {
  return (
    <mesh name={`envelope-${flight.messageId}`}>
      <boxGeometry args={[0.2, 0.2, 0.2]} />
      <meshBasicMaterial />
    </mesh>
  );
}