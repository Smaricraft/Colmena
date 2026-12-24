import { describe, expect, expectTypeOf, it } from "vitest";
import type { OfficeMessage } from "../src/model/types.ts";
import { message } from "./helpers.ts";

describe("c119_message_has_criteria", () => {
  it("requires criteria on OfficeMessage and keeps it on a fixture", () => {
    expectTypeOf<OfficeMessage>().toHaveProperty("criteria").toEqualTypeOf<
      string[]
    >();

    const built = message({
      id: "m1",
      time: "2026-12-22T10:00:00Z",
      from: "a",
      to: "b",
      criteria: ["C-01"],
    });
    expect(built.criteria).toEqual(["C-01"]);

    const empty = message({
      id: "m2",
      time: "2026-12-22T10:00:00Z",
      from: "a",
      to: "b",
    });
    expect(empty.criteria).toEqual([]);
  });
});
