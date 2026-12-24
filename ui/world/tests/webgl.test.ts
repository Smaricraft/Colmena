import { afterEach, describe, expect, it, vi } from "vitest";
import { hasWebGL, resetWebGLCacheForTests } from "../src/webgl.ts";

describe("c106_has_webgl", () => {
  afterEach(() => {
    resetWebGLCacheForTests();
    vi.restoreAllMocks();
  });

  it("returns true when webgl2 is available", () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
      (kind: string) => (kind === "webgl2" ? ({} as RenderingContext) : null),
    );
    expect(hasWebGL()).toBe(true);
  });

  it("falls back to webgl when webgl2 is missing", () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
      (kind: string) => (kind === "webgl" ? ({} as RenderingContext) : null),
    );
    expect(hasWebGL()).toBe(true);
  });

  it("returns false when neither context exists", () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
    expect(hasWebGL()).toBe(false);
  });

  it("returns false when getContext throws", () => {
    vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(() => {
      throw new Error("getContext is not implemented");
    });
    expect(hasWebGL()).toBe(false);
  });

  it("caches the first result until the test helper resets it", () => {
    const getContext = vi
      .spyOn(HTMLCanvasElement.prototype, "getContext")
      .mockReturnValue({} as RenderingContext);
    expect(hasWebGL()).toBe(true);
    getContext.mockImplementation(() => {
      throw new Error("should not be called while cached");
    });
    expect(hasWebGL()).toBe(true);

    resetWebGLCacheForTests();
    getContext.mockReturnValue(null);
    expect(hasWebGL()).toBe(false);
  });
});
