import { useEffect, useState } from "react";
import { invoke } from "../lib/bridge";
import { Check, KeyRound, RefreshCw, Trash2 } from "lucide-react";
import type {
  OpenRouterKeyStatus,
  ProviderCatalog,
  ProviderConnection,
} from "../lib/types";
import {
  formatContextLength,
  formatPrice,
  freeModels,
  providerLabel,
} from "../lib/providers";

const OPENROUTER_BASE = "https://openrouter.ai/api/v1";

function messageOf(reason: unknown): string {
  if (reason instanceof Error) return reason.message;
  if (typeof reason === "string") return reason;
  return String(reason);
}

/**
 * Free-first provider connections. The catalog is fetched live, and Miyori
 * never silently falls back to a paid model.
 */
export default function ProviderPanel({
  onChanged,
  onStartChat,
}: {
  onChanged?: () => void;
  onStartChat?: (connection: ProviderConnection) => void;
}) {
  const [connections, setConnections] = useState<ProviderConnection[]>([]);
  const [catalog, setCatalog] = useState<ProviderCatalog | null>(null);
  const [keyInput, setKeyInput] = useState("");
  const [label, setLabel] = useState("OpenRouter");
  const [modelId, setModelId] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [status, setStatus] = useState<OpenRouterKeyStatus | null>(null);

  const openrouter =
    connections.find((connection) => connection.kind === "openrouter") ?? null;

  const reload = async () => {
    try {
      const rows = await invoke<ProviderConnection[]>("list_provider_connections");
      setConnections(rows);
      const existing = rows.find((connection) => connection.kind === "openrouter");
      if (existing && !modelId) {
        setModelId(existing.modelId ?? "");
      }
    } catch (reason) {
      setError(messageOf(reason));
    }
  };

  useEffect(() => {
    void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const save = async (nextModel?: string) => {
    setBusy("save");
    setError(null);
    setNotice(null);
    try {
      const saved = await invoke<ProviderConnection>("save_provider_connection", {
        id: openrouter?.id ?? null,
        kind: "openrouter",
        label: label.trim() || "OpenRouter",
        baseUrl: OPENROUTER_BASE,
        modelId: (nextModel ?? modelId).trim() || null,
        apiKey: keyInput.trim() || null,
      });
      setKeyInput("");
      setConnections((current) => {
        const without = current.filter((connection) => connection.id !== saved.id);
        return [...without, saved];
      });
      setNotice(
        keyInput.trim()
          ? "OpenRouter key saved in Miyori's private secret store."
          : "OpenRouter connection saved.",
      );
      onChanged?.();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(null);
    }
  };

  const refreshCatalog = async () => {
    setBusy("catalog");
    setError(null);
    setNotice(null);
    try {
      const summary = await invoke<ProviderCatalog>("discover_openrouter_models");
      setCatalog(summary);
      setNotice(
        `${summary.models.length} models discovered, ${summary.freeCount} free right now.`,
      );
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(null);
    }
  };

  const testKey = async () => {
    setBusy("test");
    setError(null);
    setNotice(null);
    try {
      const result = await invoke<OpenRouterKeyStatus>("test_openrouter_key");
      setStatus(result);
      setNotice("OpenRouter accepted the key.");
    } catch (reason) {
      setStatus(null);
      setError(messageOf(reason));
    } finally {
      setBusy(null);
    }
  };

  const remove = async () => {
    if (!openrouter) return;
    setBusy("remove");
    setError(null);
    setNotice(null);
    try {
      await invoke("delete_provider_connection", { id: openrouter.id });
      setConnections((current) =>
        current.filter((connection) => connection.id !== openrouter.id),
      );
      setStatus(null);
      setModelId("");
      setNotice("Provider connection removed.");
      onChanged?.();
    } catch (reason) {
      setError(messageOf(reason));
    } finally {
      setBusy(null);
    }
  };

  const models = catalog ? freeModels(catalog.models, 8) : [];

  return (
    <section className="provider-panel" aria-labelledby="provider-panel-title">
      <div className="voice-settings-heading">
        <div>
          <span className="agent-settings-kicker">MIYORI / MODELS</span>
          <h3 id="provider-panel-title">Model providers</h3>
          <p>
            Free-first: free models depend on each provider's current limits. Miyori
            never switches to a paid model without asking.
          </p>
        </div>
        <RefreshCw size={19} />
      </div>

      {error && <div className="companion-error" role="alert">{error}</div>}
      {notice && <div className="agent-settings-notice" role="status">{notice}</div>}

      <div className="provider-connection">
        <div className="provider-connection-head">
          <div>
            <strong>{openrouter ? openrouter.label : "OpenRouter"}</strong>
            <small>
              {openrouter
                ? `${providerLabel(openrouter.kind)} · ${openrouter.baseUrl}`
                : "One key unlocks many models, including free ones."}
            </small>
          </div>
          <span className={`provider-key-state ${openrouter?.hasKey ? "saved" : ""}`}>
            {openrouter?.hasKey ? "KEY SAVED" : "NO KEY"}
          </span>
        </div>

        <div className="provider-grid">
          <label className="agent-settings-field">
            <span>Connection name</span>
            <input
              value={label}
              onChange={(event) => setLabel(event.target.value)}
              placeholder="OpenRouter"
              maxLength={64}
            />
          </label>
          <label className="agent-settings-field">
            <span>
              OpenRouter API key{" "}
              <b>{openrouter?.hasKey ? "Stored privately" : "Required once"}</b>
            </span>
            <div className="agent-secret-input">
              <KeyRound size={15} />
              <input
                type="password"
                value={keyInput}
                onChange={(event) => setKeyInput(event.target.value)}
                placeholder={openrouter?.hasKey ? "Replace saved key (optional)" : "sk-or-…"}
                autoCapitalize="none"
                autoCorrect="off"
                spellCheck={false}
              />
            </div>
            <small>Keys never enter SQLite, logs, profile exports, or the browser.</small>
          </label>
        </div>

        <div className="provider-actions">
          <button
            type="button"
            className="companion-secondary-button"
            onClick={() => void refreshCatalog()}
            disabled={busy !== null}
          >
            <RefreshCw size={14} /> {busy === "catalog" ? "Checking…" : "Refresh free models"}
          </button>
          <button
            type="button"
            className="companion-secondary-button"
            onClick={() => void testKey()}
            disabled={busy !== null || !openrouter?.hasKey}
          >
            <Check size={14} /> {busy === "test" ? "Testing…" : "Test key"}
          </button>
          {openrouter && (
            <button
              type="button"
              className="companion-secondary-button danger"
              onClick={() => void remove()}
              disabled={busy !== null}
            >
              <Trash2 size={14} /> Remove
            </button>
          )}
          <button
            type="button"
            className="companion-primary-button"
            onClick={() => void save()}
            disabled={busy !== null || (!keyInput.trim() && !openrouter)}
          >
            {busy === "save" ? "Saving…" : openrouter ? "Update" : "Connect"}
          </button>
          {openrouter?.hasKey && openrouter.modelId && onStartChat && (
            <button
              type="button"
              className="companion-secondary-button"
              onClick={() => onStartChat(openrouter)}
              disabled={busy !== null}
            >
              Chat with {openrouter.modelId.split("/").pop()}
            </button>
          )}
        </div>

        {status && (
          <p className="provider-status">
            {status.label ? `${status.label} · ` : ""}
            {status.isFreeTier === true ? "free tier" : "paid tier"}
            {status.rateLimitRequests
              ? ` · ${status.rateLimitRequests} requests / ${status.rateLimitInterval ?? "interval"}`
              : ""}
            {status.limit !== null && status.limit !== undefined
              ? ` · $${status.usage?.toFixed(2) ?? "0.00"} of $${status.limit.toFixed(2)} used`
              : status.usage !== null && status.usage !== undefined
                ? ` · $${status.usage.toFixed(2)} used`
                : ""}
          </p>
        )}

        {catalog && (
          <div className="provider-free-list">
            <div className="provider-free-head">
              <span>FREE RIGHT NOW</span>
              <small>
                {catalog.freeCount} of {catalog.models.length} models · checked live
              </small>
            </div>
            {models.length === 0 && (
              <p className="provider-empty">
                No free models are available at the moment. Try again later — the catalog
                changes frequently.
              </p>
            )}
            {models.map((model) => {
              const selected = openrouter?.modelId === model.id;
              return (
                <article className="provider-model" key={model.id}>
                  <div className="provider-model-copy">
                    <strong>{model.name}</strong>
                    <code>{model.id}</code>
                    <span className="provider-model-meta">
                      {formatContextLength(model.contextLength)}
                      <span className="provider-dot">·</span>
                      {formatPrice(model.promptPrice)} in
                      {model.supportsTools && (
                        <>
                          <span className="provider-dot">·</span>
                          <em>tools</em>
                        </>
                      )}
                    </span>
                  </div>
                  <button
                    type="button"
                    className={selected ? "provider-use selected" : "provider-use"}
                    onClick={() => void save(model.id)}
                    disabled={selected || busy !== null}
                  >
                    {selected ? "Selected" : "Use"}
                  </button>
                </article>
              );
            })}
          </div>
        )}
      </div>
    </section>
  );
}
