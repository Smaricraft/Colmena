import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "@colmena/contracts/AppInfo";
import { WorkspaceScreen } from "./workspace/WorkspaceScreen";

export default function App() {
  const [version, setVersion] = useState<string>("…");
  const [screen, setScreen] = useState<"home" | "workspace">("home");

  useEffect(() => {
    void invoke<AppInfo>("app_info").then((info) => {
      setVersion(info.version);
    });
  }, []);

  if (screen === "workspace") {
    return <WorkspaceScreen onBack={() => setScreen("home")} />;
  }

  return (
    <main>
      <h1>Colmena v{version}</h1>
      <button type="button" onClick={() => setScreen("workspace")}>
        Open the workspace
      </button>
    </main>
  );
}
