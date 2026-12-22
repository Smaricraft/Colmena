import {
  useEffect,
  useId,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
} from "react";
import "./FirstRunWizard.css";

export type WizardMode = "first-run" | "connect";

export type ProjectCheck =
  | { ok: true; root: string; name: string; branch?: string }
  | { ok: false; error: string };

export type AgentInfo = {
  id: "claude-code" | "grok-build" | "opencode";
  name: string;
  installed: boolean;
  version?: string;
};

export type FirstRunWizardProps = {
  mode: WizardMode;
  canPickFolder: boolean;
  onPickFolder: () => Promise<string | null>;
  onCheckProject: (path: string) => Promise<ProjectCheck>;
  onDetectAgents: () => Promise<AgentInfo[]>;
  onTryDemo: () => void;
  onFinish: (result: { project?: string }) => void;
  onCancel?: () => void;
  error?: string;
};

type WizardStep = "welcome" | "project" | "agents" | "done";

const AGENT_HINT: Record<AgentInfo["id"], string> = {
  "claude-code": "Install Claude Code, then run claude once to log in.",
  "grok-build": "Install Grok Build, then run grok once to log in.",
  opencode: "Install OpenCode, then run opencode once to set it up.",
};

const NONE_INSTALLED =
  "No agents found. You can still use demo mode, and connect agents later.";

function initialStep(mode: WizardMode): WizardStep {
  return mode === "connect" ? "project" : "welcome";
}

function stepLabel(mode: WizardMode, step: WizardStep): string {
  if (mode === "connect") {
    const n = step === "project" ? 1 : step === "agents" ? 2 : 3;
    return `Step ${n} of 3`;
  }
  const n =
    step === "welcome" ? 1 : step === "project" ? 2 : step === "agents" ? 3 : 4;
  return `Step ${n} of 4`;
}

function headingText(step: WizardStep): string {
  if (step === "welcome") {
    return "Welcome to Colmena";
  }
  if (step === "project") {
    return "Your project";
  }
  if (step === "agents") {
    return "Your agents";
  }
  return "Ready";
}

function foundText(check: Extract<ProjectCheck, { ok: true }>): string {
  if (check.branch) {
    return `Found ${check.name} on branch ${check.branch}`;
  }
  return `Found ${check.name}`;
}

function agentStatus(agent: AgentInfo): string {
  if (!agent.installed) {
    return "Not found";
  }
  if (agent.version) {
    return `Installed (${agent.version})`;
  }
  return "Installed";
}

export function FirstRunWizard({
  mode,
  canPickFolder,
  onPickFolder,
  onCheckProject,
  onDetectAgents,
  onTryDemo,
  onFinish,
  onCancel,
  error,
}: FirstRunWizardProps) {
  const headingId = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const [step, setStep] = useState<WizardStep>(() => initialStep(mode));
  const [folder, setFolder] = useState("");
  const [checking, setChecking] = useState(false);
  const [checkResult, setCheckResult] = useState<
    Extract<ProjectCheck, { ok: true }> | undefined
  >();
  const [checkError, setCheckError] = useState<string | undefined>();
  const [agents, setAgents] = useState<AgentInfo[] | undefined>();
  const [detecting, setDetecting] = useState(false);
  const [detectError, setDetectError] = useState<string | undefined>();
  const [locked, setLocked] = useState(false);
  const detectGen = useRef(0);
  const lastError = useRef(error);
  const detectAgentsRef = useRef(onDetectAgents);
  detectAgentsRef.current = onDetectAgents;

  useEffect(() => {
    headingRef.current?.focus();
  }, [step]);

  useEffect(() => {
    const previous = lastError.current;
    lastError.current = error;
    if (error && error !== previous) {
      setLocked(false);
    }
  }, [error]);

  useEffect(() => {
    if (step !== "agents") {
      return;
    }
    const gen = ++detectGen.current;
    setDetecting(true);
    setDetectError(undefined);
    void detectAgentsRef.current()
      .then((list) => {
        if (detectGen.current !== gen) {
          return;
        }
        setAgents(list);
        setDetecting(false);
      })
      .catch(() => {
        if (detectGen.current !== gen) {
          return;
        }
        setAgents(undefined);
        setDetectError("Could not check for agents.");
        setDetecting(false);
      });
  }, [step]);

  function onDialogKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Escape") {
      return;
    }
    if (mode === "connect") {
      event.preventDefault();
      onCancel?.();
    }
  }

  function clearCheck() {
    setCheckResult(undefined);
    setCheckError(undefined);
  }

  async function runCheck() {
    const path = folder.trim();
    if (path.length === 0 || checking) {
      return;
    }
    setChecking(true);
    setCheckError(undefined);
    setCheckResult(undefined);
    try {
      const result = await onCheckProject(path);
      if (result.ok) {
        setCheckResult(result);
      } else {
        setCheckError(result.error);
      }
    } catch {
      setCheckError("Could not check this folder.");
    } finally {
      setChecking(false);
    }
  }

  async function pickFolder() {
    if (checking) {
      return;
    }
    try {
      const picked = await onPickFolder();
      if (picked !== null) {
        setFolder(picked);
        clearCheck();
      }
    } catch {
      setCheckError("Could not open the folder picker.");
    }
  }

  function onFolderSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void runCheck();
  }

  function tryDemo() {
    if (locked) {
      return;
    }
    setLocked(true);
    onTryDemo();
  }

  function finish() {
    if (locked) {
      return;
    }
    setLocked(true);
    if (checkResult) {
      onFinish({ project: checkResult.root });
    } else {
      onFinish({});
    }
  }

  async function recheckAgents() {
    const gen = ++detectGen.current;
    setDetecting(true);
    setDetectError(undefined);
    try {
      const list = await detectAgentsRef.current();
      if (detectGen.current !== gen) {
        return;
      }
      setAgents(list);
    } catch {
      if (detectGen.current !== gen) {
        return;
      }
      setAgents(undefined);
      setDetectError("Could not check for agents.");
    } finally {
      if (detectGen.current === gen) {
        setDetecting(false);
      }
    }
  }

  const trimmedEmpty = folder.trim().length === 0;
  const noneInstalled =
    agents !== undefined &&
    (agents.length === 0 || agents.every((agent) => !agent.installed));

  return (
    <div
      className="colmena-office-first-run"
      data-testid="first-run"
      role="dialog"
      aria-modal="true"
      aria-labelledby={headingId}
      onKeyDown={onDialogKeyDown}
    >
      <p className="colmena-office-first-run-step" data-testid="wizard-step">
        {stepLabel(mode, step)}
      </p>
      <h2
        id={headingId}
        ref={headingRef}
        className="colmena-office-first-run-heading"
        data-testid="wizard-heading"
        tabIndex={-1}
      >
        {headingText(step)}
      </h2>

      {error ? (
        <p
          className="colmena-office-first-run-error"
          role="alert"
          data-testid="wizard-error"
        >
          {error}
        </p>
      ) : null}

      {step === "welcome" ? (
        <div className="colmena-office-first-run-body">
          <p>
            Colmena shows what your AI agents are doing and lets you give them
            work, each in its own copy of your project.
          </p>
          <p>
            You can look around first with simulated agents, or connect your
            project now.
          </p>
          <div className="colmena-office-first-run-actions">
            <button
              type="button"
              data-testid="wizard-demo"
              disabled={locked}
              onClick={tryDemo}
            >
              Try demo mode
            </button>
            <button
              type="button"
              data-testid="wizard-next"
              disabled={locked}
              onClick={() => setStep("project")}
            >
              Connect a project
            </button>
          </div>
        </div>
      ) : null}

      {step === "project" ? (
        <div className="colmena-office-first-run-body">
          <form onSubmit={onFolderSubmit}>
            <label className="colmena-office-first-run-label">
              Project folder
              <input
                data-testid="first-run-folder"
                value={folder}
                disabled={checking}
                onChange={(event) => {
                  setFolder(event.target.value);
                  clearCheck();
                }}
              />
            </label>
            {canPickFolder ? (
              <button
                type="button"
                data-testid="wizard-pick"
                disabled={checking}
                onClick={() => {
                  void pickFolder();
                }}
              >
                Choose folder…
              </button>
            ) : null}
            <button
              type="submit"
              data-testid="wizard-check"
              disabled={checking || trimmedEmpty}
            >
              Check
            </button>
          </form>
          {checking ? <p>Checking…</p> : null}
          {checkResult ? (
            <p data-testid="wizard-check-result">{foundText(checkResult)}</p>
          ) : null}
          {checkError ? (
            <p role="alert" data-testid="wizard-check-error">
              {checkError}
            </p>
          ) : null}
          <div className="colmena-office-first-run-actions">
            {mode === "first-run" ? (
              <button
                type="button"
                data-testid="wizard-back"
                disabled={checking}
                onClick={() => setStep("welcome")}
              >
                Back
              </button>
            ) : null}
            <button
              type="button"
              data-testid="wizard-skip"
              disabled={checking}
              onClick={() => {
                setCheckResult(undefined);
                setStep("agents");
              }}
            >
              Skip for now
            </button>
            <button
              type="button"
              data-testid="wizard-next"
              disabled={checking || !checkResult}
              onClick={() => setStep("agents")}
            >
              Next
            </button>
          </div>
        </div>
      ) : null}

      {step === "agents" ? (
        <div className="colmena-office-first-run-body">
          {detecting ? <p>Checking…</p> : null}
          {detectError ? <p role="alert">{detectError}</p> : null}
          {agents ? (
            <ul className="colmena-office-first-run-agents">
              {agents.map((agent) => (
                <li
                  key={agent.id}
                  data-testid="first-run-agent"
                  data-agent-id={agent.id}
                  data-installed={agent.installed ? "true" : "false"}
                >
                  <span>{agent.name}</span>
                  <span>{agentStatus(agent)}</span>
                  {!agent.installed ? <span>{AGENT_HINT[agent.id]}</span> : null}
                </li>
              ))}
            </ul>
          ) : null}
          {noneInstalled ? <p>{NONE_INSTALLED}</p> : null}
          <div className="colmena-office-first-run-actions">
            <button
              type="button"
              data-testid="wizard-back"
              onClick={() => setStep("project")}
            >
              Back
            </button>
            <button
              type="button"
              data-testid="wizard-recheck"
              onClick={() => {
                void recheckAgents();
              }}
            >
              Check again
            </button>
            <button
              type="button"
              data-testid="wizard-next"
              onClick={() => setStep("done")}
            >
              Next
            </button>
          </div>
        </div>
      ) : null}

      {step === "done" ? (
        <div className="colmena-office-first-run-body">
          {checkResult ? (
            <p>Colmena will open {checkResult.name}.</p>
          ) : (
            <p>You can connect a project later from the Projects menu.</p>
          )}
          <div className="colmena-office-first-run-actions">
            <button
              type="button"
              data-testid="wizard-back"
              disabled={locked}
              onClick={() => setStep("agents")}
            >
              Back
            </button>
            <button
              type="button"
              data-testid="wizard-finish"
              disabled={locked}
              onClick={finish}
            >
              Open Colmena
            </button>
          </div>
        </div>
      ) : null}

      {mode === "connect" ? (
        <button
          type="button"
          data-testid="wizard-cancel"
          onClick={() => onCancel?.()}
        >
          Cancel
        </button>
      ) : null}
    </div>
  );
}
