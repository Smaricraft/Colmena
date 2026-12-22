export type WorldAgent = {
  id: string;
  kind: string;
  name: string;
  activity: string;
  lastText: string;
  task?: string;
  branch?: string;
  parentId?: string;
};

export type WorldMessage = {
  id: string;
  time: string;
  from: string;
  to: string;
  kind: string;
};

export type Posture =
  | "typing"
  | "magnifier"
  | "whiteboard"
  | "sitting"
  | "standing"
  | "sofa";

export type Marker = "question" | "cross" | null;

export type RoomKind = "lobby" | "task";

export type Room = {
  id: string;
  kind: RoomKind;
  label: string;
  x: number;
  z: number;
  width: 6;
  depth: 6;
  agentIds: string[];
  overflow: number;
};

export type PlacedAgent = {
  id: string;
  roomId: string;
  x: number;
  z: number;
  posture: Posture;
  marker: Marker;
  agent: WorldAgent;
};

export type WorldLayout = {
  floors: { id: "main"; name: string; rooms: Room[] }[];
  agents: PlacedAgent[];
  droppedRooms: number;
  droppedAgents: number;
};

export type Flight = {
  messageId: string;
  kind: string;
  color: string;
  progress: number;
  from: { x: number; z: number };
  to: { x: number; z: number };
  position: { x: number; y: number; z: number };
};

export type SeenMessage = {
  message: WorldMessage;
  seenAt: number;
};