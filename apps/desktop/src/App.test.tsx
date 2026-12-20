import { render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() =>
    Promise.resolve({ name: "Colmena", version: "0.1.0" }),
  ),
}));

// C-07: the version component calls invoke and shows "Colmena v<version>".
describe("c07_shows_version", () => {
  it("shows the app version from invoke", async () => {
    render(<App />);
    await waitFor(() => {
      expect(screen.getByRole("heading")).toHaveTextContent("Colmena v0.1.0");
    });
  });
});