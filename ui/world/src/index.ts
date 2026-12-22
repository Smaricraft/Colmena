export type {
  Flight,
  Marker,
  PlacedAgent,
  Posture,
  Room,
  RoomKind,
  SeenMessage,
  WorldAgent,
  WorldLayout,
  WorldMessage,
} from "./model/types.ts";

export { activityLabel, agentKindLabel } from "./model/labels.ts";
export {
  layoutBuilding,
  LOBBY_ROOM_ID,
  type LayoutBuildingInput,
} from "./model/layout.ts";
export { envelopeFlights } from "./model/flights.ts";
export { makeSampleWorld } from "./sample.ts";
export { useSeenMessages } from "./hooks/useSeenMessages.ts";
export { usePrefersReducedMotion } from "./hooks/usePrefersReducedMotion.ts";
export { hasWebGL } from "./webgl.ts";

export { WorldView, type WorldViewProps } from "./components/WorldView.tsx";
export { AgentList, type AgentListProps } from "./components/AgentList.tsx";
export { WorldCard, type WorldCardProps } from "./components/WorldCard.tsx";

export { WorldScene, type WorldSceneProps } from "./scene/WorldScene.tsx";
export { Character, type CharacterProps } from "./scene/Character.tsx";
export { Envelope, type EnvelopeProps } from "./scene/Envelope.tsx";