import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "@colmena/contracts/AppInfo";
import { WorkspaceScreen } from "./workspace/WorkspaceScreen";
import { PreviewApp } from "./preview/PreviewApp";
import "./preview/preview.css";

function readPreviewFromUrl(): boolean {
  if (typeof window === "undefined") {
    return false;
  }
  return new URLSearchParams(window.location.search).has("preview");
}

function setPreviewInUrl(active: boolean) {
  const url = new URL(window.location.href);
  if (active) {
    url.searchParams.set("preview", "");
  } else {
    url.searchParams.delete("preview");
  }
  window.history.pushState({}, "", url);
}

export default function App() {
  const [version, setVersion] = useState<string>("…");
  const [preview, setPreview] = useState(() => readPreviewFromUrl());
  const [screen, setScreen] = useState<"home" | "workspace">("home");

  useEffect(() => {
    void invoke<AppInfo>("app_info").then((info) => {
      setVersion(info.version);
    });
  }, []);

  useEffect(() => {
    const onPopState = () => {
      setPreview(readPreviewFromUrl());
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  function openPreview() {
    setPreviewInUrl(true);
    setPreview(true);
  }

  function closePreview() {
    setPreviewInUrl(false);
    setPreview(false);
  }

  if (preview) {
    return <PreviewApp onExit={closePreview} />;
  }

  if (screen === "workspace") {
    return <WorkspaceScreen onBack={() => setScreen("home")} />;
  }

  return (
    <main>
      <h1>Colmena v{version}</h1>
      <button type="button" onClick={() => setScreen("workspace")}>
        Open the workspace
      </button>
      <button
        type="button"
        className="colmena-home-preview"
        onClick={openPreview}
      >
        Preview the office and the 3D world (sample data)
      </button>
    </main>
  );
}
