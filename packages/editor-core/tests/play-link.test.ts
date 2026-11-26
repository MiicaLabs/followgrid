import { describe, expect, it } from "vitest";
import { buildPlayLink, formatTimestamp, InvalidPlayLinkError, parsePlayLink } from "../src";

describe("play links", () => {
  it("builds and parses a roundtrip", () => {
    const url = buildPlayLink("mtg_01-AZ", 125);
    expect(url).toBe("followgrid://play/mtg_01-AZ?t=125");
    expect(parsePlayLink(url)).toEqual({ meetingId: "mtg_01-AZ", seconds: 125 });
    expect(parsePlayLink(buildPlayLink("a", 0))).toEqual({ meetingId: "a", seconds: 0 });
  });

  it("accepts a 64 character id and rejects 65", () => {
    expect(parsePlayLink(buildPlayLink("a".repeat(64), 1))?.meetingId).toHaveLength(64);
    expect(() => buildPlayLink("a".repeat(65), 1)).toThrow(InvalidPlayLinkError);
  });

  it.each(["", "a b", "a/b", "a?b", "é", "a.b"])("build rejects meetingId %j", (id) => {
    expect(() => buildPlayLink(id, 1)).toThrow(InvalidPlayLinkError);
  });

  it.each([-1, 1.5, Number.NaN, Number.POSITIVE_INFINITY, Number.MAX_SAFE_INTEGER + 1])(
    "build rejects seconds %s",
    (s) => {
      expect(() => buildPlayLink("abc", s)).toThrow(InvalidPlayLinkError);
    },
  );

  it.each([
    "",
    "https://play/abc?t=1",
    "followgrid://pause/abc?t=1",
    "followgrid://play/?t=1",
    "followgrid://play/abc",
    "followgrid://play/abc?t=-1",
    "followgrid://play/abc?t=1.5",
    "followgrid://play/abc?t=01",
    "followgrid://play/abc?t=1&x=2",
    "followgrid://play/abc/def?t=1",
    "followgrid://play/abc?t=99999999999999999999",
    " followgrid://play/abc?t=1",
  ])("parse rejects %j", (url) => {
    expect(parsePlayLink(url)).toBeNull();
  });

  it("formats timestamps", () => {
    expect(formatTimestamp(0)).toBe("00:00");
    expect(formatTimestamp(65)).toBe("01:05");
    expect(formatTimestamp(3599)).toBe("59:59");
    expect(formatTimestamp(3661)).toBe("1:01:01");
  });
});
