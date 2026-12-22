import { useFrame } from "@react-three/fiber";
import { useRef } from "react";
import type { Group, Mesh } from "three";
import type { PlacedAgent, Posture } from "../model/types.ts";

export type CharacterProps = {
  placed: PlacedAgent;
  selected: boolean;
  onSelect: (id: string) => void;
  reducedMotion: boolean;
};

const KIND_COLORS: Record<string, string> = {
  claude_code: "#d97706",
  cursor: "#2563eb",
  grok_build: "#111827",
  opencode: "#7c3aed",
  copilot: "#0ea5e9",
  antigravity: "#db2777",
  gemini: "#4f46e5",
  codex: "#059669",
  other: "#6b7280",
};

const FALLBACK_KIND_COLOR = "#6b7280";
const MARKER_QUESTION = "#eab308";
const MARKER_CROSS = "#dc2626";
const SELECTION_RING = "#2563eb";

function kindColor(kind: string): string {
  if (Object.hasOwn(KIND_COLORS, kind)) {
    return KIND_COLORS[kind];
  }
  return FALLBACK_KIND_COLOR;
}

function bodyHeight(posture: Posture): number {
  if (posture === "typing" || posture === "sitting" || posture === "sofa") {
    return 0.42;
  }
  return 0.62;
}

function Prop({ posture }: { posture: Posture }) {
  if (posture === "standing") {
    return null;
  }
  if (posture === "typing") {
    return (
      <mesh name="prop-typing" position={[0, 0.28, 0.45]}>
        <boxGeometry args={[0.9, 0.08, 0.45]} />
        <meshStandardMaterial color="#a16207" />
      </mesh>
    );
  }
  if (posture === "magnifier") {
    return (
      <mesh name="prop-magnifier" position={[0.28, 0.7, 0.12]}>
        <torusGeometry args={[0.12, 0.025, 8, 16]} />
        <meshStandardMaterial color="#64748b" />
      </mesh>
    );
  }
  if (posture === "whiteboard") {
    return (
      <mesh name="prop-whiteboard" position={[0, 0.85, -0.45]}>
        <boxGeometry args={[0.8, 0.55, 0.04]} />
        <meshStandardMaterial color="#e2e8f0" />
      </mesh>
    );
  }
  if (posture === "sitting") {
    return (
      <mesh name="prop-sitting" position={[0, 0.22, 0]}>
        <boxGeometry args={[0.42, 0.08, 0.42]} />
        <meshStandardMaterial color="#78716c" />
      </mesh>
    );
  }
  return (
    <mesh name="prop-sofa" position={[0, 0.18, 0]}>
      <boxGeometry args={[0.9, 0.28, 0.45]} />
      <meshStandardMaterial color="#57534e" />
    </mesh>
  );
}

export function Character({
  placed,
  selected,
  onSelect,
  reducedMotion,
}: CharacterProps) {
  const body = useRef<Group>(null);
  const marker = useRef<Mesh>(null);
  const color = kindColor(placed.agent.kind);
  const seated = bodyHeight(placed.posture);

  useFrame((state, delta) => {
    if (reducedMotion) {
      return;
    }
    if (placed.posture === "typing" && body.current) {
      body.current.position.y = Math.sin(state.clock.elapsedTime * 4) * 0.04;
    }
    if (marker.current && placed.marker) {
      marker.current.rotation.y += delta;
    }
  });

  return (
    <group
      name={`agent-${placed.id}`}
      position={[placed.x, 0, placed.z]}
      userData={{ posture: placed.posture, agentId: placed.id }}
      onClick={(event) => {
        event.stopPropagation();
        onSelect(placed.id);
      }}
    >
      <group ref={body}>
        <mesh position={[0, seated, 0]}>
          <capsuleGeometry args={[0.16, 0.28, 4, 8]} />
          <meshStandardMaterial color={color} />
        </mesh>
        <mesh position={[0, seated + 0.38, 0]}>
          <sphereGeometry args={[0.16, 12, 12]} />
          <meshStandardMaterial color={color} />
        </mesh>
      </group>
      <Prop posture={placed.posture} />
      {placed.marker === "question" ? (
        <mesh
          ref={marker}
          name="marker-question"
          position={[0, seated + 0.72, 0]}
        >
          <octahedronGeometry args={[0.1, 0]} />
          <meshStandardMaterial color={MARKER_QUESTION} />
        </mesh>
      ) : null}
      {placed.marker === "cross" ? (
        <mesh ref={marker} name="marker-cross" position={[0, seated + 0.72, 0]}>
          <boxGeometry args={[0.16, 0.16, 0.04]} />
          <meshStandardMaterial color={MARKER_CROSS} />
        </mesh>
      ) : null}
      {selected ? (
        <mesh
          name="selection-ring"
          rotation={[-Math.PI / 2, 0, 0]}
          position={[0, 0.02, 0]}
        >
          <ringGeometry args={[0.32, 0.42, 24]} />
          <meshBasicMaterial color={SELECTION_RING} />
        </mesh>
      ) : null}
    </group>
  );
}
