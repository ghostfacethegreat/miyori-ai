import type { ProviderModel } from "./types";

/**
 * Free-model selection is a view over the live catalog. Nothing here assumes a
 * specific model exists forever.
 */
export function freeModels(models: ProviderModel[], limit = 8): ProviderModel[] {
  return models
    .filter((model) => model.free)
    .sort((left, right) => {
      const explicit = Number(right.id.endsWith(":free")) - Number(left.id.endsWith(":free"));
      if (explicit !== 0) return explicit;
      const tools = Number(right.supportsTools) - Number(left.supportsTools);
      if (tools !== 0) return tools;
      return (right.contextLength ?? 0) - (left.contextLength ?? 0);
    })
    .slice(0, Math.max(0, limit));
}

export function formatContextLength(value: number | null): string {
  if (!value || value <= 0) return "context unknown";
  if (value >= 1_000_000) return `${Math.round(value / 100_000) / 10}M context`;
  if (value >= 1_000) return `${Math.round(value / 1_000)}K context`;
  return `${value} context`;
}

/** Prices arrive as USD per token; show per-million for readability. */
export function formatPrice(perToken: number | null): string {
  if (perToken === null || !Number.isFinite(perToken)) return "price unknown";
  if (perToken === 0) return "free";
  const perMillion = perToken * 1_000_000;
  if (perMillion < 0.01) return `$${perMillion.toFixed(4)} / 1M`;
  if (perMillion < 1) return `$${perMillion.toFixed(2)} / 1M`;
  return `$${perMillion.toFixed(2)} / 1M`;
}

export function providerLabel(kind: string): string {
  switch (kind) {
    case "openrouter":
      return "OpenRouter";
    case "gemini":
      return "Gemini";
    case "deepseek":
      return "DeepSeek";
    case "huggingface":
      return "Hugging Face";
    default:
      return "Custom endpoint";
  }
}
