import { describe, expect, it } from "vitest";
import { decodeFrame } from "./frames";

function exitedFrame(code: number): Uint8Array {
  const buf = new Uint8Array(5);
  buf[0] = 2;
  new DataView(buf.buffer).setInt32(1, code, true);
  return buf;
}

describe("c177_decode_frames", () => {
  it("decodes replay and data", () => {
    const replay = decodeFrame(new Uint8Array([0, 65, 66]));
    expect(replay).toEqual({ kind: "replay", bytes: new Uint8Array([65, 66]) });
    const data = decodeFrame(new Uint8Array([1, 67]).buffer);
    expect(data).toEqual({ kind: "data", bytes: new Uint8Array([67]) });
  });

  it("decodes exit codes, including no code", () => {
    expect(decodeFrame(exitedFrame(0))).toEqual({ kind: "exited", code: 0 });
    expect(decodeFrame(exitedFrame(-1))).toEqual({ kind: "exited", code: -1 });
    expect(decodeFrame(exitedFrame(-2147483648))).toEqual({
      kind: "exited",
      code: null,
    });
  });

  it("decodes overflow", () => {
    expect(decodeFrame(new Uint8Array([3]))).toEqual({ kind: "overflow" });
  });

  it("rejects malformed frames", () => {
    expect(decodeFrame(new Uint8Array([]))).toBeNull();
    expect(decodeFrame(new Uint8Array([9, 1]))).toBeNull();
    expect(decodeFrame(new Uint8Array([2, 1, 2]))).toBeNull();
  });
});
