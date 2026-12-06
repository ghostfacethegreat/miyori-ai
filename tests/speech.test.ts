import { describe, expect, it } from "vitest";
import { transcriptFromEvent } from "../src/lib/speech";

function result(transcript: string, isFinal: boolean) {
  return { isFinal, 0: { transcript }, length: 1 } as never;
}

describe("transcriptFromEvent", () => {
  it("separates final from interim results", () => {
    const { finalText, interimText } = transcriptFromEvent({
      results: [result("hello there", true), result("how are", false)],
    });
    expect(finalText).toBe("hello there");
    expect(interimText).toBe("how are");
  });

  it("trims whitespace and tolerates empty events", () => {
    expect(transcriptFromEvent({ results: [] })).toEqual({
      finalText: "",
      interimText: "",
    });
    expect(transcriptFromEvent({ results: [result("  hi  ", true)] }).finalText).toBe("hi");
  });
});
