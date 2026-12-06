import { beforeEach, describe, expect, it } from "vitest";
import { useTabs } from "./tabs";

const state = () => useTabs.getState();
const keys = () => state().tabs.map((t) => t.key);

describe("tabs", () => {
  beforeEach(() => {
    // Back to a single tab.
    const [first] = state().tabs;
    useTabs.setState({ tabs: [first!], activeKey: first!.key });
  });

  it("opens a new tab in the active tab's directory and switches to it", () => {
    state().tabs[0]!.session.getState().set({ cwd: "/Users/me/src" });
    state().newTab();
    expect(state().tabs).toHaveLength(2);
    const tab = state().tabs[1]!;
    expect(state().activeKey).toBe(tab.key);
    expect(tab.session.getState().startCwd).toBe("/Users/me/src");
    expect(tab.session).not.toBe(state().tabs[0]!.session);
  });

  it("closing the active tab activates its neighbour", () => {
    state().newTab();
    state().newTab();
    const [a, b, c] = keys();
    state().activate(b!);
    state().closeTab(b!);
    expect(keys()).toEqual([a, c]);
    expect(state().activeKey).toBe(c);
    state().closeTab(c!);
    expect(state().activeKey).toBe(a);
  });

  it("never closes the last tab", () => {
    state().closeTab(keys()[0]!);
    expect(state().tabs).toHaveLength(1);
  });

  it("restart replaces the session but keeps the place", () => {
    state().newTab();
    const [a, b] = keys();
    const old = state().tabs[1]!.session;
    old.getState().set({ cwd: "/tmp" });
    state().restart(b!);
    const [a2, b2] = keys();
    expect(a2).toBe(a);
    expect(b2).not.toBe(b);
    expect(state().activeKey).toBe(b2);
    expect(state().tabs[1]!.session).not.toBe(old);
    expect(state().tabs[1]!.session.getState().startCwd).toBe("/tmp");
  });
});
