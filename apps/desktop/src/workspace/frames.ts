/** Frames sent over the terminal channel (spec 014 C-147, spec 016 C-176). */
export type Frame =
  | { kind: "replay"; bytes: Uint8Array }
  | { kind: "data"; bytes: Uint8Array }
  | { kind: "exited"; code: number | null }
  | { kind: "overflow" };

const TAG_REPLAY = 0;
const TAG_DATA = 1;
const TAG_EXITED = 2;
const TAG_OVERFLOW = 3;
const NO_CODE = -2147483648;

/**
 * Decodes one channel message: a one-byte tag followed by the payload.
 * Returns `null` for an empty or malformed message, or an unknown tag.
 */
export function decodeFrame(raw: ArrayBuffer | Uint8Array): Frame | null {
  const buf = raw instanceof Uint8Array ? raw : new Uint8Array(raw);
  if (buf.length === 0) {
    return null;
  }
  const payload = buf.subarray(1);
  switch (buf[0]) {
    case TAG_REPLAY:
      return { kind: "replay", bytes: payload };
    case TAG_DATA:
      return { kind: "data", bytes: payload };
    case TAG_EXITED: {
      if (payload.length !== 4) {
        return null;
      }
      const code = new DataView(
        payload.buffer,
        payload.byteOffset,
        4,
      ).getInt32(0, true);
      return { kind: "exited", code: code === NO_CODE ? null : code };
    }
    case TAG_OVERFLOW:
      return { kind: "overflow" };
    default:
      return null;
  }
}
