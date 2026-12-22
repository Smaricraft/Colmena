import "./vitest-world-mock.tsx";
import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import App from "../App.tsx";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() =>
    Promise.resolve({ name: "Colmena", version: "0.1.0" }),
  ),
}));

afterEach(() => {
  cleanup();
  window.history.pushState({}, "", "/");
});

describe("c170_preview_button_opens_preview", () => {
  it("opens the preview from the home button", async () => {
    const user = userEvent.setup();
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("heading")).toHaveTextContent("Colmena v0.1.0");
    });
    await user.click(
      screen.getByRole("button", {
        name: "Preview the office and the 3D world (sample data)",
      }),
    );
    expect(screen.getByTestId("colmena-preview")).toBeInTheDocument();
    expect(
      screen.getByText("Preview with sample data. Nothing here is real yet."),
    ).toBeInTheDocument();
  });
});

describe("c170_query_opens_preview", () => {
  it("opens the preview when the URL has ?preview", async () => {
    window.history.pushState({}, "", "/?preview");
    render(<App />);
    await waitFor(() => {
      expect(screen.getByTestId("colmena-preview")).toBeInTheDocument();
    });
  });
});

describe("c170_back_returns_home", () => {
  it("returns to the home screen when Back is pressed", async () => {
    const user = userEvent.setup();
    window.history.pushState({}, "", "/?preview");
    render(<App />);
    await screen.findByTestId("colmena-preview");
    await user.click(screen.getByRole("button", { name: "Back" }));
    await waitFor(() => {
      expect(screen.getByRole("heading")).toHaveTextContent("Colmena v0.1.0");
    });
    expect(screen.queryByTestId("colmena-preview")).not.toBeInTheDocument();
  });
});

describe("c170_tabs", () => {
  it("uses a tablist and moves selection with arrow keys", async () => {
    const user = userEvent.setup();
    window.history.pushState({}, "", "/?preview");
    render(<App />);
    await screen.findByTestId("colmena-preview");

    const tablist = screen.getByRole("tablist");
    const office = within(tablist).getByRole("tab", { name: "Office" });
    const world = within(tablist).getByRole("tab", { name: "3D world" });
    expect(office).toHaveAttribute("aria-selected", "true");
    expect(world).toHaveAttribute("aria-selected", "false");
    expect(screen.getByRole("tabpanel", { name: /Office/ })).toBeVisible();

    office.focus();
    await user.keyboard("{ArrowRight}");
    expect(world).toHaveFocus();
    expect(world).toHaveAttribute("aria-selected", "true");
    expect(office).toHaveAttribute("aria-selected", "false");
    expect(screen.getByRole("tabpanel", { hidden: false })).toHaveAttribute(
      "id",
      expect.stringContaining("world"),
    );
  });
});