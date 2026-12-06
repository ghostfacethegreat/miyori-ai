import { describe, expect, it } from "vitest";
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
