import { describe, expect, it } from "vitest";
import { abbreviatePath, contentRows, formatDuration } from "./format";
import { HistoryCursor, pushHistory } from "@/editor/history";

describe("abbreviatePath", () => {
  it("replaces the home directory with ~", () => {
    expect(abbreviatePath("/Users/me", "/Users/me")).toBe("~");
    expect(abbreviatePath("/Users/me/src/glide", "/Users/me/")).toBe("~/src/glide");
  });
  it("leaves other paths alone", () => {
    expect(abbreviatePath("/Users/meme", "/Users/me")).toBe("/Users/meme");
    expect(abbreviatePath("/tmp", null)).toBe("/tmp");
    expect(abbreviatePath(null, "/Users/me")).toBe("");
  });
});

describe("formatDuration", () => {
  it("picks a readable unit", () => {
    expect(formatDuration(42)).toBe("42ms");
    expect(formatDuration(4200)).toBe("4.2s");
    expect(formatDuration(42_000)).toBe("42s");
    expect(formatDuration(125_000)).toBe("2m 5s");
    expect(formatDuration(120_000)).toBe("2m");
  });
});

describe("contentRows", () => {
  const rows = (lines: string[], cursor: number | null) => contentRows(lines.length, (i) => lines[i]!, cursor);
  it("trims trailing blank rows", () => {
    expect(rows(["a", "b", "", "  "], null)).toBe(2);
    expect(rows(["", ""], null)).toBe(0);
  });
  it("keeps the cursor row visible while running", () => {
    expect(rows(["Password:", "", ""], 0)).toBe(1);
    expect(rows(["a", "", ""], 2)).toBe(3);
  });
});

describe("HistoryCursor", () => {
  it("walks back and forth and restores the draft", () => {
    const c = new HistoryCursor(["ls", "git status"]);
    expect(c.prev("draft")).toBe("git status");
    expect(c.prev("git status")).toBe("ls");
    expect(c.prev("ls")).toBeNull();
    expect(c.next()).toBe("git status");
    expect(c.next()).toBe("draft");
    expect(c.next()).toBeNull();
  });
  it("is empty-safe", () => {
    const c = new HistoryCursor([]);
    expect(c.prev("x")).toBeNull();
    expect(c.next()).toBeNull();
  });
});

describe("pushHistory", () => {
  it("skips blanks and repeats", () => {
    expect(pushHistory(["ls"], "ls")).toEqual(["ls"]);
    expect(pushHistory(["ls"], "  ")).toEqual(["ls"]);
    expect(pushHistory(["ls"], "pwd")).toEqual(["ls", "pwd"]);
  });
});
