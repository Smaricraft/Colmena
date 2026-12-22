import { Html } from "@react-three/drei";
import type { Room, WorldLayout } from "../model/types.ts";

/** Room groups use label and index, never room id alone (task id "lobby" vs lobby). */
export function roomGroupName(room: Room, index: number): string {
  return `room-${index}-${room.label}`;
}

export function labelGroupName(room: Room, index: number): string {
  return `label-${index}-${room.label}`;
}

export type BuildingProps = {
  layout: WorldLayout;
};

const ROOM_SIZE = 6;
const WALL_HEIGHT = 1.2;
const WALL_THICKNESS = 0.15;

function roomLabelText(label: string, overflow: number): string {
  return overflow > 0 ? `${label} +${overflow}` : label;
}

export function Building({ layout }: BuildingProps) {
  const rooms = layout.floors[0]?.rooms ?? [];
  let maxX = ROOM_SIZE;
  let maxZ = ROOM_SIZE;
  for (const room of rooms) {
    maxX = Math.max(maxX, Math.abs(room.x) + ROOM_SIZE);
    maxZ = Math.max(maxZ, Math.abs(room.z) + ROOM_SIZE);
  }
  const slabW = maxX * 2 + 4;
  const slabD = maxZ * 2 + 4;

  return (
    <group>
      <mesh name="floor-main" position={[0, -0.05, 0]}>
        <boxGeometry args={[slabW, 0.1, slabD]} />
        <meshStandardMaterial color="#cbd5e1" />
      </mesh>

      {rooms.map((room, index) => {
        const isLobby = room.label === "Lobby";
        const tileColor = isLobby ? "#93c5fd" : "#e2e8f0";
        const half = ROOM_SIZE / 2;

        return (
          <group
            key={roomGroupName(room, index)}
            name={roomGroupName(room, index)}
            position={[room.x, 0, room.z]}
          >
            <mesh position={[0, 0.02, 0]}>
              <boxGeometry args={[ROOM_SIZE, 0.04, ROOM_SIZE]} />
              <meshStandardMaterial color={tileColor} />
            </mesh>
            <mesh position={[-half, WALL_HEIGHT / 2, 0]}>
              <boxGeometry args={[WALL_THICKNESS, WALL_HEIGHT, ROOM_SIZE]} />
              <meshStandardMaterial color="#94a3b8" />
            </mesh>
            <mesh position={[0, WALL_HEIGHT / 2, -half]}>
              <boxGeometry args={[ROOM_SIZE, WALL_HEIGHT, WALL_THICKNESS]} />
              <meshStandardMaterial color="#94a3b8" />
            </mesh>
            <group
              name={labelGroupName(room, index)}
              position={[0, 1.6, 0]}
              userData={{
                text: roomLabelText(room.label, room.overflow),
              }}
            >
              <Html center>
                {roomLabelText(room.label, room.overflow)}
              </Html>
            </group>
          </group>
        );
      })}
    </group>
  );
}