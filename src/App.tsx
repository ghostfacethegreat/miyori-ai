import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Activity,
  ArrowUp,
  AudioLines,
  Bot,
  ChevronDown,
  CircleHelp,
  Command,
  FolderOpen,
  Gauge,
  Layers3,
  MessageCircle,
  MoreHorizontal,
  Paperclip,
  Plus,
  Settings2,
  ShieldCheck,
  Sparkles,
  Square,
  WandSparkles,
  X,
} from "lucide-react";
import { appendAssistantText, makeMessage } from "./lib/chat";
import type {
  AgentUpdatePayload,
  ChatMessage,
  ErrorPayload,
  GooseStatus,
  StreamPayload,
} from "./lib/types";

const INITIAL_GREETING: ChatMessage = {
  id: "miyori-greeting",
  role: "assistant",
  content:
    "I'm here. Once Goose is connected, we can work through ideas, explore your files, and build things together. Pick a workspace below and send me your first message.",
  createdAt: Date.now(),
};

export default function App() {
  const [goose, setGoose] = useState<GooseStatus | null>(null);
  const [workspace, setWorkspace] = useState("");
  const [draft, setDraft] = useState("");
  const [messages, setMessages] = useState<ChatMessage[]>([INITIAL_GREETING]);
  const [streaming, setStreaming] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [activity, setActivity] = useState<string | null>(null);
  const composerRef = useRef<HTMLTextAreaElement>(null);
  const assistantIdRef = useRef<string | null>(null);

  const refreshGoose = useCallback(async () => {
    try {
      const result = await invoke<GooseStatus>("detect_goose");
      setGoose(result);
    } catch (error) {
      setGoose({
        available: false,
        executablePath: null,
        version: null,
        message: String(error),
      });
    }
  }, []);

  useEffect(() => {
    void refreshGoose();
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const attach = async () => {
      const streamListener = await listen<StreamPayload>("miyori:stream", ({ payload }) => {
        const id = assistantIdRef.current;
        if (id) setMessages((current) => appendAssistantText(current, id, payload.text));
      });
      const finishedListener = await listen("miyori:finished", () => {
        setStreaming(false);
        setActivity(null);
        assistantIdRef.current = null;
      });
      const errorListener = await listen<ErrorPayload>("miyori:error", ({ payload }) => {
        setNotice(payload.message);
        setStreaming(false);
        setActivity(null);
        assistantIdRef.current = null;
      });
      const updateListener = await listen<AgentUpdatePayload>("miyori:agent-update", ({ payload }) => {
        const serialized = String(JSON.stringify(payload.update) ?? "");
        if (serialized.toLowerCase().includes("tool")) setActivity("Goose is using a tool");
      });
      const permissionListener = await listen("miyori:permission-required", () => {
        setNotice("Goose requested tool permission. Miyori currently declines tool approvals until the approval interface is implemented.");
      });
      const all = [streamListener, finishedListener, errorListener, updateListener, permissionListener];
      if (disposed) all.forEach((unlisten) => unlisten());
      else unlisteners.push(...all);
    };

    void attach();
    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, [refreshGoose]);

  const chooseWorkspace = async () => {
    try {
      const selected = await open({ directory: true, multiple: false, title: "Choose Miyori workspace" });
      if (typeof selected === "string") setWorkspace(selected);
    } catch (error) {
      setNotice(`Could not open folder picker: ${String(error)}`);
    }
  };

  const send = async () => {
    const prompt = draft.trim();
    if (!prompt || streaming) return;
    if (!goose?.available) {
      setNotice("Goose CLI was not found. Install Goose or configure GOOSE_BINARY, then refresh the connection status.");
      return;
    }
    if (!workspace.trim()) {
      setNotice("Choose a working folder first. Goose tools will operate with the permissions configured for that workspace.");
      return;
    }

    const assistantId = crypto.randomUUID();
    assistantIdRef.current = assistantId;
    setMessages((current) => [
      ...current,
      makeMessage("user", prompt),
      makeMessage("assistant", "", assistantId),
    ]);
    setDraft("");
    setStreaming(true);
    setActivity("Connecting to Goose");
    setNotice(null);

    try {
      await invoke("run_prompt", { prompt, workingDirectory: workspace });
    } catch (error) {
      setNotice(String(error));
      setStreaming(false);
      setActivity(null);
      assistantIdRef.current = null;
    }
  };

  const stop = async () => {
    setActivity("Stopping Goose…");
    try {
      await invoke("cancel_prompt");
    } catch (error) {
      setNotice(`Could not cancel the active request: ${String(error)}`);
    }
  };

  const handleComposerKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void send();
    }
  };

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand-lockup">
          <div className="brand-mark"><span>月</span></div>
          <div className="brand-copy"><strong>miyori</strong><span>YOUR AI COMPANION</span></div>
          <button className="icon-button sidebar-more" aria-label="More options"><MoreHorizontal size={18} /></button>
        </div>

        <button className="new-chat-button" onClick={() => { setMessages([INITIAL_GREETING]); setNotice(null); }}>
          <Plus size={17} /> <span>New conversation</span> <kbd>⌘ K</kbd>
        </button>

        <div className="nav-section-label">WORKSPACE</div>
        <nav className="primary-nav" aria-label="Main navigation">
          <button className="nav-item active"><MessageCircle size={17} /><span>Chat</span><span className="nav-indicator" /></button>
          <button className="nav-item" disabled title="Coming after the Goose integration milestone"><Bot size={17} /><span>Agents</span><span className="soon-label">SOON</span></button>
          <button className="nav-item" disabled title="Coming after the Goose integration milestone"><WandSparkles size={17} /><span>Characters</span><span className="soon-label">SOON</span></button>
          <button className="nav-item" disabled title="Coming after the Goose integration milestone"><Layers3 size={17} /><span>Skills & tools</span><span className="soon-label">SOON</span></button>
        </nav>

        <div className="nav-section-label recent-label">RECENT</div>
        <div className="empty-recents"><span className="empty-dot" />Your conversations will appear here.</div>

        <div className="sidebar-bottom">
          <div className="engine-card">
            <div className="engine-card-top"><span className={`status-dot ${goose?.available ? "online" : "offline"}`} /><span>GOOSE ENGINE</span><button className="icon-button tiny" onClick={() => void refreshGoose()} aria-label="Refresh Goose status"><Activity size={14} /></button></div>
            <strong>{goose?.available ? "Ready to connect" : "Not connected"}</strong>
            <p>{goose?.available ? goose.version ?? "Goose CLI detected" : "Install Goose to begin"}</p>
          </div>
          <button className="nav-item settings-item" disabled title="Settings are coming in a later milestone"><Settings2 size={17} /><span>Settings</span></button>
          <div className="profile-row"><div className="profile-avatar">J</div><div className="profile-meta"><strong>Local workspace</strong><span>Personal edition</span></div><ChevronDown size={15} className="muted-icon" /></div>
        </div>
      </aside>

      <main className="main-area">
        <header className="topbar">
          <div className="breadcrumb"><span>Workspace</span><span className="breadcrumb-separator">/</span><strong>Chat</strong></div>
          <div className="topbar-actions">
            <div className="privacy-chip"><ShieldCheck size={13} /><span>LOCAL-FIRST</span></div>
            <button className="icon-button" aria-label="Help"><CircleHelp size={17} /></button>
            <button className="icon-button" aria-label="More"><MoreHorizontal size={18} /></button>
          </div>
        </header>

        <div className="chat-page">
          <div className="chat-scroll">
            <section className="welcome-section">
              <div className="companion-orb-wrap">
                <div className="orb-glow" />
                <div className="companion-orb"><div className="orb-spark spark-one" /><div className="orb-spark spark-two" /><div className="orb-moon">月</div><div className="orb-ring ring-one" /><div className="orb-ring ring-two" /></div>
                <span className="orbit-star star-a">✦</span><span className="orbit-star star-b">✧</span>
              </div>
              <div className="eyebrow"><span className="eyebrow-line" />YOUR COMPANION, YOUR WORLD<span className="eyebrow-line" /></div>
              <h1>Make room for <em>possibility.</em></h1>
              <p className="welcome-copy">A thoughtful companion, powered by Goose.<br />Your agents, your characters, your way.</p>
            </section>

            {messages.length > 1 && (
              <section className="conversation" aria-live="polite">
                {messages.slice(1).map((message) => (
                  <article className={`message-row ${message.role}`} key={message.id}>
                    {message.role === "assistant" && <div className="message-avatar">月</div>}
                    <div className={`message-content ${message.role}`}>
                      <div className="message-author">{message.role === "assistant" ? "MIYORI" : "YOU"}</div>
                      <p>{message.content || (streaming ? <span className="typing-indicator"><i /><i /><i /></span> : "")}</p>
                    </div>
                  </article>
                ))}
                {activity && <div className="activity-line"><span className="activity-pulse" />{activity}</div>}
              </section>
            )}
          </div>

          <div className="composer-dock">
            {notice && <div className="notice-banner"><span>{notice}</span><button className="icon-button tiny" onClick={() => setNotice(null)} aria-label="Dismiss notice"><X size={14} /></button></div>}
            {!goose?.available && (
              <div className="connect-banner"><div className="connect-icon"><Gauge size={17} /></div><div><strong>Goose isn't connected yet</strong><span>Install the Goose CLI, then refresh to connect your agent engine.</span></div><button onClick={() => void refreshGoose()}>Check again</button></div>
            )}
            <div className="workspace-picker">
              <div className="workspace-label"><FolderOpen size={14} /><span>WORKING FOLDER</span></div>
              <button className={`workspace-select ${workspace ? "selected" : ""}`} onClick={() => void chooseWorkspace()}><span>{workspace || "Choose a folder for Goose to work in"}</span><FolderOpen size={15} /></button>
            </div>
            <div className="composer">
              <textarea
                ref={composerRef}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={handleComposerKeyDown}
                placeholder="Message Miyori..."
                rows={1}
                disabled={streaming}
                aria-label="Message Miyori"
              />
              <div className="composer-toolbar">
                <div className="composer-tools"><button className="tool-button" disabled title="Attachments are coming soon"><Paperclip size={16} /></button><button className="tool-button mode-button" disabled title="Agent modes are coming soon"><Sparkles size={15} /><span>Goose agent</span><ChevronDown size={13} /></button></div>
                <div className="composer-right"><span className="send-hint">Enter to send · Shift + Enter for new line</span><button className="send-button" onClick={() => void (streaming ? stop() : send())} disabled={!streaming && (!draft.trim() || !goose?.available)} aria-label={streaming ? "Stop response" : "Send message"}>{streaming ? <Square size={13} fill="currentColor" /> : <ArrowUp size={18} />}</button></div>
              </div>
            </div>
            <div className="composer-footnote"><ShieldCheck size={12} /><span>The selected folder sets Goose’s working directory. It is not an OS sandbox. Goose tools inherit the access granted to the Goose process.</span></div>
          </div>
        </div>

        <footer className="statusbar"><div><span className={`status-dot ${goose?.available ? "online" : "offline"}`} />{goose?.available ? "Goose detected" : "Waiting for Goose"}<span className="status-divider">·</span>Prototype 0.1.0</div><div><AudioLines size={13} /> Voice coming later <span className="status-divider">·</span><Command size={12} /> Shortcuts</div></footer>
      </main>
    </div>
  );
}
