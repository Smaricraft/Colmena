import "@react-three/fiber";
import type { PlacedAgent } from "../model/types.ts";

export type CharacterProps = {
  placed: PlacedAgent;
  selected: boolean;
  onSelect: (id: string) => void;
  reducedMotion: boolean;
};

export function Character({
  placed,
  selected,
  onSelect,
  reducedMotion,
}: CharacterProps) {
  void selected;
  void onSelect;
  void reducedMotion;

  return (
    <group name={`agent-${placed.id}`}>
      <mesh>
        <boxGeometry args={[0.4, 0.4, 0.4]} />
        <meshBasicMaterial />
      </mesh>
    </group>
  );
}