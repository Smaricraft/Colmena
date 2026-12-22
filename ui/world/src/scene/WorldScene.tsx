import "@react-three/fiber";
import type { Flight, WorldLayout } from "../model/types.ts";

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
  void layout;
  void flights;
  void selectedId;
  void onSelect;
  void reducedMotion;

  return <group name="world-scene-placeholder" />;
}