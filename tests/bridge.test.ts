import { afterEach, describe, expect, it, vi } from "vitest";
import { convertFileSrc } from "../src/lib/bridge";

describe("browser bridge", () => {
  it("maps server-side avatar paths to the avatar route", () => {
    expect(convertFileSrc("/Users/me/Library/Application Support/miyori/avatars/hana.vrm")).toBe(
      "/avatars/hana.vrm",
    );
    expect(convertFileSrc("C:\\Users\\me\\avatars\\hana.vrm")).toBe("/avatars/hana.vrm");
  });

  it("keeps URLs the browser can already load", () => {
    expect(convertFileSrc("https://example.com/a.vrm")).toBe("https://example.com/a.vrm");
    expect(convertFileSrc("blob:http://localhost/123")).toBe("blob:http://localhost/123");
  });

  it("encodes file names safely", () => {
    expect(convertFileSrc("/tmp/avatars/hana moon.vrm")).toBe("/avatars/hana%20moon.vrm");
  });

  it("passes empty values through", () => {
    expect(convertFileSrc("")).toBe("");
  });
});

describe("browser bridge server token", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.resetModules();
  });

  async function loadBridge(token: string | null, fetchImpl: typeof fetch) {
    const store = new Map<string, string>();
    if (token) store.set("miyori.serverToken", token);
    const dispatched: string[] = [];
    vi.stubGlobal("window", {
      sessionStorage: {
        getItem: (key: string) => store.get(key) ?? null,
        setItem: (key: string, value: string) => void store.set(key, value),
        removeItem: (key: string) => void store.delete(key),
      },
      location: { href: "http://127.0.0.1:8787/" },
      history: { replaceState: vi.fn() },
      dispatchEvent: (event: Event) => {
        dispatched.push(event.type);
        return true;
      },
      addEventListener: vi.fn(),
    });
    vi.stubGlobal("fetch", fetchImpl);
    vi.resetModules();
    const bridge = await import("../src/lib/bridge");
    return { bridge, store, dispatched };
  }

  it("sends the stored token as a bearer header", async () => {
    let seenAuthorization: string | null = null;
    const fetchImpl = vi.fn(async (_url: unknown, init?: RequestInit) => {
      seenAuthorization = new Headers(init?.headers).get("authorization");
      return { status: 200, ok: true, text: async () => "[]" };
    }) as unknown as typeof fetch;
    const { bridge } = await loadBridge("s3cret", fetchImpl);
    await bridge.invoke("list_sessions");
    expect(seenAuthorization).toBe("Bearer s3cret");
  });

  it("appends the token to avatar URLs for headerless loaders", async () => {
    const fetchImpl = vi.fn(async () => ({
      status: 200,
      ok: true,
      text: async () => "[]",
    })) as unknown as typeof fetch;
    const { bridge } = await loadBridge("a b", fetchImpl);
    expect(bridge.convertFileSrc("/tmp/avatars/hana.vrm")).toBe(
      "/avatars/hana.vrm?token=a%20b",
    );
  });

  it("dispatches an unauthorized event on HTTP 401", async () => {
    const fetchImpl = vi.fn(async () => ({
      status: 401,
      ok: false,
      text: async () => JSON.stringify({ error: "A valid Miyori server token is required." }),
    })) as unknown as typeof fetch;
    const { bridge, dispatched } = await loadBridge(null, fetchImpl);
    await expect(bridge.invoke("list_sessions")).rejects.toThrow(/token is required/);
    expect(dispatched).toContain("miyori:unauthorized");
  });
});
