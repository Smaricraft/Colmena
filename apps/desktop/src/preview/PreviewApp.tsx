import {
  lazy,
  Suspense,
  useCallback,
  useId,
  useState,
  type KeyboardEvent,
} from "react";
import { PreviewOfficeTab } from "./PreviewOfficeTab.tsx";
import { SAMPLE_FIRST_AGENT_ID } from "./sample-office.ts";
import "./preview.css";

const PreviewWorldTab = lazy(() =>
  import("./PreviewWorldTab.tsx").then((module) => ({
    default: module.PreviewWorldTab,
  })),
);

export type PreviewAppProps = {
  onExit: () => void;
};

type PreviewTab = "office" | "world";

const TABS: Array<{ id: PreviewTab; label: string }> = [
  { id: "office", label: "Office" },
  { id: "world", label: "3D world" },
];

export function PreviewApp({ onExit }: PreviewAppProps) {
  const reactId = useId();
  const [tab, setTab] = useState<PreviewTab>("office");
  const [officeSelectedId, setOfficeSelectedId] = useState<string | undefined>(
    undefined,
  );
  const [worldSelectedId, setWorldSelectedId] = useState<string | undefined>(
    undefined,
  );

  const onOpenInOffice = useCallback(() => {
    setTab("office");
    setOfficeSelectedId(SAMPLE_FIRST_AGENT_ID);
  }, []);

  function tabDomId(id: PreviewTab): string {
    return `${reactId}-tab-${id}`;
  }

  function panelDomId(id: PreviewTab): string {
    return `${reactId}-panel-${id}`;
  }

  function onTabKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    const current = TABS.findIndex((item) => item.id === tab);
    if (current < 0) {
      return;
    }
    let next = current;
    if (event.key === "ArrowRight" || event.key === "ArrowDown") {
      next = (current + 1) % TABS.length;
    } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
      next = (current - 1 + TABS.length) % TABS.length;
    } else if (event.key === "Home") {
      next = 0;
    } else if (event.key === "End") {
      next = TABS.length - 1;
    } else {
      return;
    }
    event.preventDefault();
    const nextTab = TABS[next];
    if (!nextTab) {
      return;
    }
    setTab(nextTab.id);
    document.getElementById(tabDomId(nextTab.id))?.focus();
  }

  return (
    <div className="colmena-preview" data-testid="colmena-preview">
      <header className="colmena-preview-header">
        <p className="colmena-preview-banner">
          Preview with sample data. Nothing here is real yet.
        </p>
        <button type="button" className="colmena-preview-back" onClick={onExit}>
          Back
        </button>
      </header>

      <div
        className="colmena-preview-tabs"
        role="tablist"
        aria-label="Preview sections"
      >
        {TABS.map(({ id, label }) => {
          const selected = tab === id;
          return (
            <button
              key={id}
              type="button"
              role="tab"
              id={tabDomId(id)}
              aria-selected={selected ? "true" : "false"}
              aria-controls={panelDomId(id)}
              tabIndex={selected ? 0 : -1}
              className="colmena-preview-tab"
              onClick={() => setTab(id)}
              onKeyDown={onTabKeyDown}
            >
              {label}
            </button>
          );
        })}
      </div>

      <div
        role="tabpanel"
        id={panelDomId("office")}
        aria-labelledby={tabDomId("office")}
        hidden={tab !== "office"}
        className="colmena-preview-panel"
      >
        {tab === "office" ? (
          <PreviewOfficeTab
            selectedId={officeSelectedId}
            onSelectAgent={setOfficeSelectedId}
          />
        ) : null}
      </div>

      <div
        role="tabpanel"
        id={panelDomId("world")}
        aria-labelledby={tabDomId("world")}
        hidden={tab !== "world"}
        className="colmena-preview-panel"
      >
        {tab === "world" ? (
          <Suspense fallback={<p className="colmena-preview-loading">Loading…</p>}>
            <PreviewWorldTab
              selectedId={worldSelectedId}
              onSelect={setWorldSelectedId}
              onOpenInOffice={onOpenInOffice}
            />
          </Suspense>
        ) : null}
      </div>
    </div>
  );
}