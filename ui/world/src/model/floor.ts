import type { Room, WorldLayout } from "./types.ts";

export const ROOM_SIZE = 6;
const SLAB_PADDING = 4;

/** Slab size in world units; shared by Building and the isometric camera (C-106). */
export function computeFloorSlab(
  rooms: readonly Pick<Room, "x" | "z">[],
): { slabW: number; slabD: number } {
  let maxX = ROOM_SIZE;
  let maxZ = ROOM_SIZE;
  for (const room of rooms) {
    maxX = Math.max(maxX, Math.abs(room.x) + ROOM_SIZE);
    maxZ = Math.max(maxZ, Math.abs(room.z) + ROOM_SIZE);
  }
  return {
    slabW: maxX * 2 + SLAB_PADDING,
    slabD: maxZ * 2 + SLAB_PADDING,
  };
}

const FIT_ZOOM_REFERENCE = 18;
const FIT_SPAN_REFERENCE = 16;

export function orthographicZoomForSlab(slabW: number, slabD: number): number {
  const span = Math.max(slabW, slabD);
  return (FIT_ZOOM_REFERENCE * FIT_SPAN_REFERENCE) / span;
}

export function orthographicZoomForLayout(layout: WorldLayout): number {
  const rooms = layout.floors[0]?.rooms ?? [];
  const { slabW, slabD } = computeFloorSlab(rooms);
  return orthographicZoomForSlab(slabW, slabD);
}

/** Only agents in the LOBBY_BUCKET room; a task whose id is lobby is still kind task. */
export function isLobbyRoom(room: Room): boolean {
  return room.kind === "lobby";
}