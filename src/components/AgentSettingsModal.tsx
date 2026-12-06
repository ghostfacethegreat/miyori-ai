import { useEffect, useState, type FormEvent } from "react";
import { invoke, isBrowser } from "../lib/bridge";
import { Activity, Cloud, KeyRound, Laptop, Save, Volume2, X } from "lucide-react";
import ProviderPanel from "./ProviderPanel";

type VoiceSettings = {
  provider: "elevenlabs" | string;
  voiceId: string;
  modelId: string;
  hasApiKey: boolean;
};

type AgentSettings = {
  mode: "remote" | "local" | string;
  endpoint: string;
  workspace: string;
  hasSecret: boolean;
};

const DEFAULT_VOICE_SETTINGS: VoiceSettings = {
  provider: "elevenlabs",
  voiceId: "",
  modelId: "eleven_v4_turbo",
  hasApiKey: false,
};

/** The server may omit fields or send nulls; the form trims these strings. */
function normalizeVoiceSettings(
  result: Partial<VoiceSettings> & { hasKey?: boolean },
): VoiceSettings {
  return {
    ...DEFAULT_VOICE_SETTINGS,
    ...result,
    voiceId: result.voiceId ?? "",
    modelId: result.modelId ?? DEFAULT_VOICE_SETTINGS.modelId,
    hasApiKey: result.hasApiKey ?? result.hasKey ?? false,
  };
}

export default function AgentSettingsModal({
  onClose,
  onSaved,
  onStartProviderChat,
}: {
  onClose: () => void;
  onSaved: () => void;
  onStartProviderChat?: (connectionId: string) => void;
}) {
  const [settings, setSettings] = useState<AgentSettings>({
    mode: "remote",
    endpoint: "",
    workspace: "/workspace",
    hasSecret: false,
  });
  const [secret, setSecret] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [connectionTesting, setConnectionTesting] = useState(false);
  const [connectionNotice, setConnectionNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [voiceSettings, setVoiceSettings] = useState<VoiceSettings>(DEFAULT_VOICE_SETTINGS);
  const [voiceKey, setVoiceKey] = useState("");
  const [voiceSaving, setVoiceSaving] = useState(false);
  const [voiceTesting, setVoiceTesting] = useState(false);
  const [voiceNotice, setVoiceNotice] = useState<string | null>(null);
  const [voiceError, setVoiceError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    void invoke<AgentSettings>("get_agent_settings")
      .then((result) => {
        if (active) setSettings(result);
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : String(reason));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    void invoke<VoiceSettings>("get_voice_settings")
      .then((result) => {
        if (active) setVoiceSettings(normalizeVoiceSettings(result));
      })
      .catch((reason: unknown) => {
        if (active) setVoiceError(reason instanceof Error ? reason.message : String(reason));
      });
    return () => {
      active = false;
    };
  }, []);

  const saveRemote = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      const result = await invoke<AgentSettings>("save_remote_agent_settings", {
        endpoint: settings.endpoint.trim(),
        workspace: settings.workspace.trim(),
        secret,
      });
      setSettings(result);
      setSecret("");
      setNotice("Remote agent settings saved. The secret stays in the OS credential store. Restart Miyori if an agent was already connected.");
      onSaved();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const testAgentConnection = async () => {
    if (connectionTesting || saving) return;
    setConnectionTesting(true);
    setConnectionNotice(null);
    setError(null);
    try {
      const result = await invoke<string>("test_agent_connection");
      setConnectionNotice(result);
      onSaved();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setConnectionTesting(false);
    }
  };

  const saveVoice = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (voiceSaving) return;
    setVoiceSaving(true);
    setVoiceError(null);
    setVoiceNotice(null);
    try {
      const result = await invoke<VoiceSettings>("save_voice_settings", {
        apiKey: voiceKey,
        voiceId: voiceSettings.voiceId.trim(),
        modelId: voiceSettings.modelId,
      });
      setVoiceSettings(normalizeVoiceSettings(result));
      setVoiceKey("");
      setVoiceNotice(
        isBrowser
          ? "Voice settings saved. The API key stays on the Miyori server."
          : "Voice settings saved. The API key remains in the OS credential store.",
      );
    } catch (reason) {
      setVoiceError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setVoiceSaving(false);
    }
  };

  const testVoice = async () => {
    if (voiceTesting) return;
    if (!voiceSettings.hasApiKey || !voiceSettings.voiceId.trim()) {
      setVoiceError("Save an ElevenLabs API key and voice ID before testing.");
      return;
    }
    const approved = window.confirm(
      "This sends a short sample to ElevenLabs, uses credits from your provider account, and is processed under your account's data-retention policy. Continue?"
    );
    if (!approved) return;
    setVoiceTesting(true);
    setVoiceError(null);
    setVoiceNotice(null);
    try {
      const bytes = await invoke<number[]>("synthesize_voice", {
        text: "Hello. I'm Miyori. It's lovely to meet you.",
      });
      const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: "audio/mpeg" }));
      const audio = new Audio(url);
      audio.onended = () => URL.revokeObjectURL(url);
      audio.onerror = () => URL.revokeObjectURL(url);
      await audio.play();
      setVoiceNotice("Voice sample generated and playing.");
    } catch (reason) {
      setVoiceError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setVoiceTesting(false);
    }
  };

  const useLocal = async () => {
    setSaving(true);
    setError(null);
    setNotice(null);
    try {
      await invoke("use_local_agent_runtime");
      setSettings((current) => ({ ...current, mode: "local" }));
      setSecret("");
      setNotice("Local Goose is now the selected runtime. No remote fallback will be attempted.");
      onSaved();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="agent-settings-backdrop">
      <section className="agent-settings-dialog" role="dialog" aria-modal="true" aria-labelledby="agent-settings-title">
        <header className="agent-settings-header">
          <div>
            <span className="agent-settings-kicker">MIYORI / RUNTIME</span>
            <h2 id="agent-settings-title">Agent connection</h2>
            <p>Choose where Miyori's agent runs. Cloud is the default.</p>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close agent settings"><X size={18} /></button>
        </header>

        {error && <div className="companion-error" role="alert">{error}</div>}
        {notice && <div className="agent-settings-notice" role="status">{notice}</div>}
        {connectionNotice && <div className="agent-settings-notice" role="status">{connectionNotice}</div>}
        {loading ? (
          <div className="companion-empty">Loading secure runtime settings…</div>
        ) : (
          <>
            {isBrowser ? (
              <div className="agent-settings-notice" role="status">
                Remote Goose/ACP is not available in the browser build yet. Chat uses
                local Ollama or a model provider configured below.
              </div>
            ) : (
            <form className="agent-settings-form" onSubmit={(event) => void saveRemote(event)}>
              <div className="agent-runtime-choice">
                <div className={settings.mode === "remote" ? "runtime-choice active" : "runtime-choice"}>
                  <Cloud size={18} />
                  <span><strong>Remote agent</strong><small>Run Goose on a hosted or self-managed server.</small></span>
                  <span className="runtime-default">DEFAULT</span>
                </div>
                <div className={settings.mode === "local" ? "runtime-choice active" : "runtime-choice"}>
                  <Laptop size={18} />
                  <span><strong>Local Goose</strong><small>Run the Goose CLI on this Mac instead.</small></span>
                </div>
              </div>

              <label className="agent-settings-field">
                <span>Remote ACP endpoint</span>
                <input
                  value={settings.endpoint}
                  onChange={(event) => setSettings((current) => ({ ...current, endpoint: event.target.value }))}
                  placeholder="https://agent.example.com"
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  required
                />
                <small>Use HTTPS or WSS. The standard /acp path is added automatically.</small>
              </label>

              <label className="agent-settings-field">
                <span>Remote workspace path</span>
                <input
                  value={settings.workspace}
                  onChange={(event) => setSettings((current) => ({ ...current, workspace: event.target.value }))}
                  placeholder="/workspace"
                  autoCapitalize="none"
                  autoCorrect="off"
                  spellCheck={false}
                  required
                />
                <small>This folder exists on the agent server, not on this Mac.</small>
              </label>

              <label className="agent-settings-field">
                <span>Goose server secret <b>{settings.hasSecret ? "Saved in OS keyring" : "Required"}</b></span>
                <div className="agent-secret-input">
                  <KeyRound size={15} />
                  <input
                    type="password"
                    value={secret}
                    onChange={(event) => setSecret(event.target.value)}
                    placeholder={settings.hasSecret ? "Enter a new secret to rotate it" : "Paste the server secret"}
                    autoComplete="new-password"
                    required={!settings.hasSecret}
                  />
                </div>
                <small>The secret is never returned to the interface or written to profile JSON, logs, or app settings.</small>
              </label>

              <div className="agent-settings-footer">
                <button type="button" className="companion-secondary-button" onClick={() => void useLocal()} disabled={saving}>
                  <Laptop size={14} /> Use local Goose
                </button>
                <button type="button" className="companion-secondary-button" onClick={() => void testAgentConnection()} disabled={connectionTesting || saving || (settings.mode === "remote" && (!settings.endpoint.trim() || (!secret.trim() && !settings.hasSecret)))}>
                  <Activity size={14} /> {connectionTesting ? "Testing…" : "Test connection"}
                </button>
                <button type="submit" className="companion-primary-button" disabled={saving || !settings.endpoint.trim() || (!secret.trim() && !settings.hasSecret)}>
                  <Save size={14} /> {saving ? "Saving…" : "Save remote"}
                </button>
              </div>
            </form>
            )}
            <ProviderPanel
              onChanged={onSaved}
              onStartChat={(connection) => onStartProviderChat?.(connection.id)}
            />
            <section className="voice-settings-panel" aria-labelledby="voice-settings-title">
              <div className="voice-settings-heading">
                <div>
                  <span className="agent-settings-kicker">MIYORI / VOICE</span>
                  <h3 id="voice-settings-title">Natural voice</h3>
                  <p>Built-in system speech is free and works without an account. ElevenLabs is an optional paid voice add-on.</p>
                </div>
                <Volume2 size={19} />
              </div>
              {voiceError && <div className="companion-error" role="alert">{voiceError}</div>}
              {voiceNotice && <div className="agent-settings-notice" role="status">{voiceNotice}</div>}
              <form className="agent-settings-form voice-form" onSubmit={(event) => void saveVoice(event)}>
                <label className="agent-settings-field">
                  <span>Optional ElevenLabs API key <b>{voiceSettings.hasApiKey ? (isBrowser ? "Saved on the Miyori server" : "Saved in OS keyring") : "Not required"}</b></span>
                  <div className="agent-secret-input">
                    <KeyRound size={15} />
                    <input
                      type="password"
                      value={voiceKey}
                      onChange={(event) => setVoiceKey(event.target.value)}
                      placeholder={voiceSettings.hasApiKey ? "Enter a new key to rotate it" : "Paste your API key"}
                      autoComplete="new-password"
                      required={false}
                    />
                  </div>
                </label>
                <label className="agent-settings-field">
                  <span>Optional ElevenLabs voice ID</span>
                  <input
                    value={voiceSettings.voiceId}
                    onChange={(event) => setVoiceSettings((current) => ({ ...current, voiceId: event.target.value }))}
                    placeholder="Your ElevenLabs voice ID"
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    required
                  />
                  <small>Only needed when using the optional ElevenLabs test voice. Chat replies use the free built-in system voice by default.</small>
                </label>
                <label className="agent-settings-field">
                  <span>Optional neural speech model</span>
                  <select
                    value={voiceSettings.modelId}
                    onChange={(event) => setVoiceSettings((current) => ({ ...current, modelId: event.target.value }))}
                  >
                    <option value="eleven_v4_turbo">Eleven v4 Turbo · lower latency</option>
                    <option value="eleven_v4">Eleven v4 · expressive</option>
                    <option value="eleven_multilingual_v2">Multilingual v2</option>
                  </select>
                </label>
                <div className="voice-settings-actions">
                  <button type="button" className="companion-secondary-button" onClick={() => void testVoice()} disabled={voiceTesting || voiceSaving || !voiceSettings.hasApiKey || !voiceSettings.voiceId.trim()}>
                    <Volume2 size={14} /> {voiceTesting ? "Generating…" : "Test voice"}
                  </button>
                  <button type="submit" className="companion-primary-button" disabled={voiceSaving || !voiceSettings.voiceId.trim() || (!voiceKey.trim() && !voiceSettings.hasApiKey)}>
                    <Save size={14} /> {voiceSaving ? "Saving…" : "Save voice"}
                  </button>
                </div>
              </form>
              <p className="voice-cost-note">Free by default: reply speech uses the built-in macOS system voice and sends no text to a cloud speech provider. The ElevenLabs test below is optional, uses your own provider credits, sends its sample text to ElevenLabs, and follows that account's data-retention policy. Miyori never buys credits or locks the free voice behind a paid plan.</p>
            </section>
            <p className="agent-settings-footnote">
              {isBrowser
                ? "This browser build keeps conversations, companions, agents and memory in Miyori's local database. Model provider keys stay on the Miyori server and are never sent to the browser."
                : "Miyori does not host an agent server yet. Connect to a Goose server you control or a hosted provider. Requests, files, and tools run on that server under its security policy. Changing servers resets remote session links; transcripts remain on this device. Restart Miyori after changing the runtime."}
            </p>
          </>
        )}
      </section>
    </div>
  );
}
