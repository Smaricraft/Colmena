import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ChatPanel } from "../src/components/ChatPanel.tsx";

describe("c144_turns_plain_text", () => {
  it("renders prompts and replies as plain text", () => {
    const malicious = "<b>x</b>";
    render(
      <ChatPanel
        turns={[
          {
            id: "1",
            prompt: malicious,
            reply: malicious,
            ended: "done",
            truncated: true,
          },
        ]}
        busy={false}
        onSend={() => {}}
        onCancel={() => {}}
      />,
    );
    expect(screen.getByTestId("chat-turn")).toBeInTheDocument();
    expect(screen.getAllByText(malicious)).toHaveLength(2);
    expect(screen.getByText("done")).toBeInTheDocument();
    expect(
      screen.getByText("(part of the reply was dropped)"),
    ).toBeInTheDocument();
    expect(document.querySelector("b")).toBeNull();
  });
});

describe("c144_send_rules", () => {
  it("disables Send when empty, busy or over the character limit", async () => {
    const user = userEvent.setup();
    const onSend = vi.fn();
    render(
      <ChatPanel turns={[]} busy={false} onSend={onSend} onCancel={() => {}} />,
    );

    const send = screen.getByRole("button", { name: "Send" });
    expect(send).toBeDisabled();

    await user.type(screen.getByRole("textbox"), "hi");
    expect(send).toBeEnabled();
    await user.click(send);
    expect(onSend).toHaveBeenCalledWith("hi");

    onSend.mockClear();
    const long = "x".repeat(16_001);
    await user.clear(screen.getByRole("textbox"));
    await user.click(screen.getByRole("textbox"));
    await user.paste(long);
    expect(send).toBeDisabled();
  });
});

describe("c144_cancel_only_when_busy", () => {
  it("shows Cancel only while busy", () => {
    const { rerender } = render(
      <ChatPanel turns={[]} busy={false} onSend={() => {}} onCancel={() => {}} />,
    );
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();

    rerender(
      <ChatPanel turns={[]} busy onSend={() => {}} onCancel={() => {}} />,
    );
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });
});

describe("c144_disabled_reason", () => {
  it("replaces the compose area with the disabled reason but keeps turns", () => {
    render(
      <ChatPanel
        turns={[{ id: "1", prompt: "Hi", reply: "There" }]}
        busy={false}
        onSend={() => {}}
        onCancel={() => {}}
        disabledReason="Session ended"
      />,
    );
    expect(screen.getByText("Session ended")).toBeInTheDocument();
    expect(screen.getByText("Hi")).toBeInTheDocument();
    expect(screen.getByText("There")).toBeInTheDocument();
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });
});