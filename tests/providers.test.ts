import { describe, expect, it } from "vitest";
import { formatContextLength, formatPrice, freeModels, providerLabel } from "../src/lib/providers";
import type { ProviderModel } from "../src/lib/types";

function model(overrides: Partial<ProviderModel> & { id: string }): ProviderModel {
  return {
    name: overrides.id,
    contextLength: 32_000,
    promptPrice: 0,
    completionPrice: 0,
    free: true,
    supportsTools: false,
    inputModalities: ["text"],
    description: "",
    ...overrides,
  };
}

describe("free model selection", () => {
  it("returns only free models and respects the limit", () => {
    const models = [
      model({ id: "a/free:free" }),
      model({ id: "b/paid", free: false, promptPrice: 0.000001 }),
      model({ id: "c/free:free" }),
    ];
    expect(freeModels(models, 1).map((item) => item.id)).toEqual(["a/free:free"]);
    expect(freeModels(models).map((item) => item.id)).toEqual(["a/free:free", "c/free:free"]);
  });

  it("prefers explicit :free variants, then tool support, then context", () => {
    const models = [
      model({ id: "zero/price", contextLength: 1_000_000 }),
      model({ id: "tools/free:free", supportsTools: true, contextLength: 8_000 }),
      model({ id: "plain/free:free", contextLength: 200_000 }),
    ];
    expect(freeModels(models).map((item) => item.id)).toEqual([
      "tools/free:free",
      "plain/free:free",
      "zero/price",
    ]);
  });

  it("never invents a free model", () => {
    expect(freeModels([])).toEqual([]);
    expect(freeModels([model({ id: "b/paid", free: false })])).toEqual([]);
  });
});

describe("catalog formatting", () => {
  it("formats context sizes", () => {
    expect(formatContextLength(1_048_576)).toBe("1M context");
    expect(formatContextLength(131_072)).toBe("131K context");
    expect(formatContextLength(null)).toBe("context unknown");
  });

  it("formats per-token prices as per-million", () => {
    expect(formatPrice(0)).toBe("free");
    expect(formatPrice(0.0000005)).toBe("$0.50 / 1M");
    expect(formatPrice(null)).toBe("price unknown");
  });

  it("labels provider kinds", () => {
    expect(providerLabel("openrouter")).toBe("OpenRouter");
    expect(providerLabel("huggingface")).toBe("Hugging Face");
    expect(providerLabel("something-else")).toBe("Custom endpoint");
  });
});
