import { Canvas, useFrame } from "@react-three/fiber";
import { useEffect, useMemo, useRef, useState } from "react";
import { usePrefersReducedMotion } from "../hooks/usePrefersReducedMotion.ts";
import { useSeenMessages } from "../hooks/useSeenMessages.ts";
import { orthographicZoomForLayout } from "../model/floor.ts";
import { layoutBuilding } from "../model/layout.ts";
import type { WorldAgent, WorldMessage } from "../model/types.ts";
import { FlightDriver } from "../scene/FlightDriver.tsx";
import { hasWebGL } from "../webgl.ts";
import { AgentList } from "./AgentList.tsx";
import { WorldCard } from "./WorldCard.tsx";
import "./WorldView.css";

export type WorldViewProps = {
  projectName: string;
  agents: readonly WorldAgent[];
  messages: readonly WorldMessage[];
  criteria?: Record<string, string[]>;
  selectedId?: string;
  onSelect: (id?: string) => void;
  onOpenInOffice: (id: string) => void;
  debug?: boolean;
};

type FpsSamplerProps = {
  enabled: boolean;
  onSample: (fps: number) => void;
};

function FpsSampler({ enabled, onSample }: FpsSamplerProps) {
  const frameCount = useRef(0);

  useFrame(() => {
    if (enabled) {
      frameCount.current += 1;
    }
  });

  useEffect(() => {
    if (!enabled) {
      return;
    }
    const id = window.setInterval(() => {
      onSample(frameCount.current);
      frameCount.current = 0;
    }, 1000);
    return () => window.clearInterval(id);
  }, [enabled, onSample]);

  return null;
}

export function WorldView({
  projectName,
  agents,
  messages,
  criteria,
  selectedId,
  onSelect,
  onOpenInOffice,
  debug,
}: WorldViewProps) {
  const [now, setNow] = useState(() => Date.now());
  const [fps, setFps] = useState(0);
  const webgl = hasWebGL();
  const reducedMotion = usePrefersReducedMotion();

  const layout = useMemo(
    () => layoutBuilding({ projectName, agents }),
    [projectName, agents],
  );
  const cameraZoom = useMemo(
    () => orthographicZoomForLayout(layout),
    [layout],
  );
  const seen = useSeenMessages(messages, now);

  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);

  const selectedAgent =
    selectedId !== undefined
      ? agents.find((agent) => agent.id === selectedId)
      : undefined;
  const cardCriteria =
    selectedId !== undefined ? (criteria?.[selectedId] ?? []) : [];

  const selectAgent = (id: string) => onSelect(id);

  return (
    <div className="colmena-world-view">
      <div className="colmena-world-view-stage">
        {webgl ? (
          <div className="colmena-world-canvas-wrap" data-testid="world-canvas">
            <Canvas
              orthographic
              frameloop={reducedMotion ? "demand" : "always"}
              camera={{ position: [20, 20, 20], zoom: cameraZoom }}
              onCreated={({ camera }) => {
                camera.lookAt(0, 0, 0);
                camera.updateProjectionMatrix();
              }}
            >
              <FpsSampler enabled={debug === true} onSample={setFps} />
              <FlightDriver
                seen={seen}
                layout={layout}
                reducedMotion={reducedMotion}
                selectedId={selectedId}
                onSelect={selectAgent}
              />
            </Canvas>
          </div>
        ) : (
          <p className="colmena-world-fallback" data-testid="world-fallback">
            The 3D view needs WebGL, which is not available here. The agent list
            and the office still work.
          </p>
        )}
        {selectedAgent ? (
          <WorldCard
            agent={selectedAgent}
            criteria={cardCriteria}
            onOpenInOffice={onOpenInOffice}
            onClose={() => onSelect(undefined)}
          />
        ) : null}
        {debug && webgl ? (
          <div className="colmena-world-fps" data-testid="world-fps">
            {fps} fps
          </div>
        ) : null}
      </div>
      <AgentList
        layout={layout}
        agents={agents}
        messages={messages}
        now={now}
        selectedId={selectedId}
        onSelect={selectAgent}
      />
    </div>
  );
}