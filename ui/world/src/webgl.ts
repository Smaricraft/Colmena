let webglAvailable: boolean | undefined;

export function hasWebGL(): boolean {
  if (webglAvailable !== undefined) {
    return webglAvailable;
  }
  try {
    const canvas = document.createElement("canvas");
    const context =
      canvas.getContext("webgl2") ?? canvas.getContext("webgl");
    webglAvailable = context !== null;
  } catch {
    webglAvailable = false;
  }
  return webglAvailable;
}

/** Test helper: reset cached WebGL detection. */
export function resetWebGLCacheForTests(): void {
  webglAvailable = undefined;
}