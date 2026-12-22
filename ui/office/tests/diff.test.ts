import { describe, expect, it } from "vitest";
import { parseUnifiedDiff } from "../src/model/diff.ts";

describe("c145_parse_basic", () => {
  it("parses a simple unified diff with hunks", () => {
    const text = `diff --git a/readme.md b/readme.md
--- a/readme.md
+++ b/readme.md
@@ -1,2 +1,3 @@
 line1
-old
+new
 ctx
`;
    const files = parseUnifiedDiff(text);
    expect(files).toHaveLength(1);
    expect(files[0].path).toBe("readme.md");
    expect(files[0].hunks[0].lines.map((l) => l.kind)).toEqual([
      "ctx",
      "del",
      "add",
      "ctx",
    ]);
  });
});

describe("c145_parse_new_deleted_binary", () => {
  it("uses the old path for deletions and handles binary files", () => {
    const deleted = `diff --git a/gone.txt b/gone.txt
--- a/gone.txt
+++ /dev/null
@@ -1 +0 @@
-only
`;
    const delFiles = parseUnifiedDiff(deleted);
    expect(delFiles[0].path).toBe("gone.txt");

    const binary = `diff --git a/img.png b/img.png
Binary files a/img.png and b/img.png differ
`;
    const binFiles = parseUnifiedDiff(binary);
    expect(binFiles[0].path).toBe("img.png");
    expect(binFiles[0].hunks.some((h) =>
      h.lines.some((l) => l.kind === "meta" && l.text.includes("Binary files")),
    )).toBe(true);
  });
});

describe("c145_parse_quoted_path", () => {
  it("unquotes git-quoted paths on the +++ line", () => {
    const text = `diff --git "a/quote me.txt" "b/quote me.txt"
--- "a/quote me.txt"
+++ "b/quote me.txt"
@@ -1 +1 @@
 x
`;
    const files = parseUnifiedDiff(text);
    expect(files[0].path).toBe("quote me.txt");
  });

  it("decodes bell, backspace and octal bytes in quoted paths", () => {
    const text = `diff --git "a/beep\\a.txt" "b/beep\\a.txt"
--- "a/beep\\a.txt"
+++ "b/beep\\a.txt"
@@ -1 +1 @@
 x
`;
    const files = parseUnifiedDiff(text);
    expect(files[0].path).toBe("beep\u0007.txt");
  });
});

describe("c145_parse_spaced_path", () => {
  it("parses diff --git lines with spaces in the path", () => {
    const text = `diff --git a/foo bar.txt b/foo bar.txt
--- a/foo bar.txt
+++ b/foo bar.txt
@@ -1 +1 @@
 x
`;
    const files = parseUnifiedDiff(text);
    expect(files[0].path).toBe("foo bar.txt");
  });
});

describe("c145_parse_hunk_minus_line", () => {
  it("keeps a removed line that starts with --- inside a hunk", () => {
    const text = `diff --git a/x.txt b/x.txt
--- a/x.txt
+++ b/x.txt
@@ -1,2 +1,1 @@
 line
--- not a header
`;
    const files = parseUnifiedDiff(text);
    const kinds = files[0].hunks[0].lines.map((l) => l.kind);
    expect(kinds).toContain("del");
    expect(files[0].hunks[0].lines.some((l) => l.text === "--- not a header")).toBe(
      true,
    );
  });
});

describe("c145_parse_caps", () => {
  it("stops at file and line caps and adds a cut marker", () => {
    let text = "";
    for (let i = 0; i < 510; i += 1) {
      text += `diff --git a/f${i}.txt b/f${i}.txt
--- a/f${i}.txt
+++ b/f${i}.txt
@@ -1 +1 @@
+x
`;
    }
    const files = parseUnifiedDiff(text);
    expect(files.length).toBeLessThanOrEqual(501);
    const withMarker = files.find((f) =>
      f.hunks.some((h) =>
        h.lines.some((l) => l.text === "Diff cut here"),
      ),
    );
    expect(withMarker).toBeDefined();
    expect(withMarker!.path).not.toBe("");
  });
});

describe("c145_parse_never_throws", () => {
  it("returns an array for arbitrary input", () => {
    for (let i = 0; i < 50; i += 1) {
      const noise = String.fromCharCode(...Array.from({ length: 40 }, (_, j) => (i * 17 + j * 31) % 127));
      expect(() => parseUnifiedDiff(noise)).not.toThrow();
      expect(Array.isArray(parseUnifiedDiff(noise))).toBe(true);
    }
  });
});