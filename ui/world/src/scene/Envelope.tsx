import "@react-three/fiber";
import type { Flight } from "../model/types.ts";

export type EnvelopeProps = {
  flight: Flight;
};

export function Envelope({ flight }: EnvelopeProps) {
  return (
    <mesh
      name={`envelope-${flight.messageId}`}
      position={[flight.position.x, flight.position.y, flight.position.z]}
      userData={{ kind: flight.kind }}
    >
      <boxGeometry args={[0.28, 0.18, 0.04]} />
      <meshBasicMaterial color={flight.color} />
    </mesh>
  );
}
