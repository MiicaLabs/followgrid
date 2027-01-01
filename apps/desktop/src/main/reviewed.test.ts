import { describe, expect, it } from "vitest";
import { baseline, markReviewed, needsReview, type Store } from "./reviewed";

function memory(): Store & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return { data, getItem: (key) => data.get(key) ?? null, setItem: (key, value) => void data.set(key, value) };
}

const DAY = 86_400_000;

describe("needsReview", () => {
  it("never asks for a meeting that ended before the first run", () => {
    const store = memory();
    baseline(store, 10 * DAY);
    expect(needsReview(store, { id: "old", ended_at_ms: 9 * DAY }, 11 * DAY)).toBe(false);
  });

  it("asks for a meeting that ended after the first run until it is reviewed", () => {
    const store = memory();
    baseline(store, 10 * DAY);
    const fresh = { id: "new", ended_at_ms: 10 * DAY + 1000 };
    expect(needsReview(store, fresh, 11 * DAY)).toBe(true);
    markReviewed(store, "new");
    expect(needsReview(store, fresh, 11 * DAY)).toBe(false);
  });

  it("keeps the first baseline, and does not ask for a meeting still running", () => {
    const store = memory();
    expect(baseline(store, 5 * DAY)).toBe(5 * DAY);
    expect(baseline(store, 9 * DAY)).toBe(5 * DAY);
    expect(needsReview(store, { id: "live", ended_at_ms: null })).toBe(false);
  });

  it("reads a store that fails as reviewed", () => {
    const broken: Store = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(needsReview(broken, { id: "x", ended_at_ms: 1e15 })).toBe(false);
    expect(() => markReviewed(broken, "x")).not.toThrow();
  });
});
