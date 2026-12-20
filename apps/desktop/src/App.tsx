import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppInfo } from "@colmena/contracts/AppInfo";

export default function App() {
  const [version, setVersion] = useState<string>("…");

  useEffect(() => {
    void invoke<AppInfo>("app_info").then((info) => {
      setVersion(info.version);
    });
  }, []);

  return (
    <main>
      <h1>Colmena v{version}</h1>
    </main>
  );
}