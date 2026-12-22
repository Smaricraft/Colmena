import { useState } from "react";
import "./ChatPanel.css";

export type ChatTurn = {
  id: string;
  prompt: string;
  reply: string;
  ended?: string;
  truncated?: boolean;
};

export type ChatPanelProps = {
  turns: readonly ChatTurn[];
  busy: boolean;
  onSend: (text: string) => void;
  onCancel: () => void;
  disabledReason?: string;
};

const PROMPT_MIN = 1;
const PROMPT_MAX = 16_000;

export function ChatPanel({
  turns,
  busy,
  onSend,
  onCancel,
  disabledReason,
}: ChatPanelProps) {
  const [draft, setDraft] = useState("");

  const tooLong = draft.length > PROMPT_MAX;
  const canSend =
    !busy &&
    !disabledReason &&
    draft.length >= PROMPT_MIN &&
    draft.length <= PROMPT_MAX;

  function submit() {
    if (!canSend) {
      return;
    }
    onSend(draft);
    setDraft("");
  }

  if (disabledReason) {
    return (
      <div className="colmena-office-chat-panel" data-testid="chat-panel">
        <p className="colmena-office-chat-disabled">{disabledReason}</p>
      </div>
    );
  }

  return (
    <div className="colmena-office-chat-panel" data-testid="chat-panel">
      <ul className="colmena-office-chat-turns">
        {turns.map((turn) => (
          <li
            key={turn.id}
            className="colmena-office-chat-turn"
            data-testid="chat-turn"
          >
            <p className="colmena-office-chat-prompt">{turn.prompt}</p>
            <p className="colmena-office-chat-reply">{turn.reply}</p>
            {turn.ended ? (
              <p className="colmena-office-chat-ended">{turn.ended}</p>
            ) : null}
            {turn.truncated ? (
              <p className="colmena-office-chat-truncated">
                (part of the reply was dropped)
              </p>
            ) : null}
          </li>
        ))}
      </ul>

      <div className="colmena-office-chat-compose">
        <textarea
          className="colmena-office-chat-input"
          value={draft}
          onChange={(event) => setDraft(event.target.value)}
          rows={3}
          aria-label="Chat prompt"
        />
        <div className="colmena-office-chat-actions">
          <button type="button" disabled={!canSend} onClick={submit}>
            Send
          </button>
          {busy ? (
            <button type="button" onClick={onCancel}>
              Cancel
            </button>
          ) : null}
        </div>
        {tooLong ? (
          <p className="colmena-office-chat-limit">
            Prompt is too long ({draft.length} / {PROMPT_MAX}).
          </p>
        ) : null}
      </div>
    </div>
  );
}