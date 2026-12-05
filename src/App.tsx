import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import CompanionLibrary from "./components/CompanionLibrary";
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
import {
  appendActivityForSession,
  appendMessages,
  appendStreamChunk,
  displayPermissionLabel,
  errorMessage,
  filterSessions,
  isAbsoluteWorkspace,
  lastAssistantMessageId,
  makeMessage,
  normalizeMessages,
  normalizeSession,
  normalizeSessions,
  permissionOptionTone,
  setSessionMessages,
  sortSessions,
  summarizeAgentUpdate,
  summarizePermissionRequest,
  truncateMiddle,
  upsertSession,
} from "./lib/chat";
import type {
  ActivityItem,
  ActivitySummary,
  ActivePermissionRequest,
  AgentUpdatePayload,
  CancelledPayload,
  ChatMessage,
  ErrorPayload,
  GooseStatus,
  PermissionOption,
  PermissionRequiredPayload,
  SessionPayload,
  SessionSummary,
  SessionUpdatedPayload,
  StreamPayload,
} from "./lib/types";

export default function App() {
  const [goose, setGoose] = useState<GooseStatus | null>(null);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [sessionQuery, setSessionQuery] = useState("");
  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const [transcripts, setTranscripts] = useState<Record<string, ChatMessage[]>>({});
  const [activity, setActivity] = useState<Record<string, ActivityItem[]>>({});
  const [cancelledAt, setCancelledAt] = useState<Record<string, number>>({});
  const [draft, setDraft] = useState("");
  const [runningSessionId, setRunningSessionId] = useState<string | null>(null);
  const [loadingSessions, setLoadingSessions] = useState(true);
  const [loadingTranscript, setLoadingTranscript] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [permissionRequest, setPermissionRequest] = useState<ActivePermissionRequest | null>(null);
  const [resolvingPermission, setResolvingPermission] = useState(false);
  const [showCompanionLibrary, setShowCompanionLibrary] = useState(false);

  const selectedIdRef = useRef<string | null>(null);
  const runningIdRef = useRef<string | null>(null);
  const sessionsRef = useRef<SessionSummary[]>([]);
  const transcriptsRef = useRef<Record<string, ChatMessage[]>>({});
  const assistantIdsRef = useRef<Record<string, string>>({});
  const transcriptRequestRef = useRef(0);
  const permissionSessionRef = useRef<string | null>(null);
  const permissionDialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    sessionsRef.current = sessions;
  }, [sessions]);

  useEffect(() => {
    transcriptsRef.current = transcripts;
  }, [transcripts]);

  const refreshGoose = useCallback(async () => {
    try {
      const result = await invoke<GooseStatus>("detect_goose");
      setGoose(result);
    } catch (error) {
      setGoose({
        available: false,
        executablePath: null,
        version: null,
        message: errorMessage(error),
      });
    }
  }, []);

  const loadTranscript = useCallback(async (sessionId: string) => {
    const request = transcriptRequestRef.current + 1;
    transcriptRequestRef.current = request;
    setLoadingTranscript(true);
    try {
      const raw = await invoke<unknown>("get_messages", { sessionId });
      const messages = normalizeMessages(raw);
      if (runningIdRef.current !== sessionId) {
        setTranscripts((current) => setSessionMessages(current, sessionId, messages));
      }
    } catch (error) {
      if (selectedIdRef.current === sessionId) {
        setNotice(`Could not load this transcript: ${errorMessage(error)}`);
      }
    } finally {
      if (request === transcriptRequestRef.current) setLoadingTranscript(false);
    }
  }, []);

  const selectSession = useCallback(
    async (session: SessionSummary) => {
      selectedIdRef.current = session.sessionId;
      permissionSessionRef.current = null;
      setSelectedSessionId(session.sessionId);
      setDraft("");
      setNotice(null);
      setPermissionRequest(null);
      await loadTranscript(session.sessionId);
    },
    [loadTranscript],
  );

  const refreshSessions = useCallback(
    async (autoSelect = true) => {
      setLoadingSessions(true);
      try {
        const raw = await invoke<unknown>("list_sessions");
        const list = sortSessions(normalizeSessions(raw));
        sessionsRef.current = list;
        setSessions(list);

        if (autoSelect && !selectedIdRef.current && list.length > 0) {
          const first = list[0];
          if (first) await selectSession(first);
        }
      } catch (error) {
        setNotice(`Could not load sessions: ${errorMessage(error)}`);
      } finally {
        setLoadingSessions(false);
      }
    },
    [selectSession],
  );

  const completeRun = useCallback((sessionId: string) => {
    if (runningIdRef.current === sessionId) {
      runningIdRef.current = null;
      setRunningSessionId(null);
    }
    delete assistantIdsRef.current[sessionId];
  }, []);

  const recordActivity = useCallback((sessionId: string, summary: ActivitySummary) => {
    setActivity((current) => appendActivityForSession(current, sessionId, summary));
  }, []);

  useEffect(() => {
    void refreshGoose();
    void refreshSessions();

    let disposed = false;
    const unlisteners: Array<() => void> = [];

    const attach = async () => {
      const streamListener = await listen<StreamPayload>("miyori:stream", ({ payload }) => {
        if (!payload?.sessionId || typeof payload.text !== "string") return;
        const sessionId = payload.sessionId;
        const assistantId =
          assistantIdsRef.current[sessionId] ??
          lastAssistantMessageId(transcriptsRef.current[sessionId] ?? []);
        if (!assistantId) return;
        setTranscripts((current) => appendStreamChunk(current, sessionId, assistantId, payload.text));
      });

      const updateListener = await listen<AgentUpdatePayload>("miyori:agent-update", ({ payload }) => {
        if (!payload?.sessionId || payload.sessionId !== selectedIdRef.current) return;
        const summary = summarizeAgentUpdate(payload.update);
        if (summary) recordActivity(payload.sessionId, summary);
      });

      const permissionListener = await listen<PermissionRequiredPayload>(
        "miyori:permission-required",
        ({ payload }) => {
          if (!payload?.sessionId || payload.sessionId !== selectedIdRef.current) return;
          if (!payload.requestId) return;

          const view = summarizePermissionRequest(payload.request);
          permissionSessionRef.current = payload.sessionId;
          setPermissionRequest({
            sessionId: payload.sessionId,
            requestId: String(payload.requestId),
            ...view,
          });
          recordActivity(payload.sessionId, {
            message: "Permission requested — waiting for your choice",
            level: "info",
          });
        },
      );

      const errorListener = await listen<ErrorPayload>("miyori:error", ({ payload }) => {
        if (!payload?.message) return;
        if (payload.sessionId && payload.sessionId !== selectedIdRef.current) return;
        setNotice(payload.message);
        const sessionId = payload.sessionId ?? runningIdRef.current;
        if (sessionId) {
          completeRun(sessionId);
          recordActivity(sessionId, { message: payload.message, level: "error" });
        }
      });

      const finishedListener = await listen<SessionPayload>("miyori:finished", ({ payload }) => {
        if (!payload?.sessionId) return;
        completeRun(payload.sessionId);
      });

      const cancelledListener = await listen<CancelledPayload>("miyori:cancelled", ({ payload }) => {
        if (!payload?.sessionId) return;
        completeRun(payload.sessionId);
        setCancelledAt((current) => ({ ...current, [payload.sessionId]: Date.now() }));
        if (payload.sessionId === selectedIdRef.current) {
          setNotice("Response stopped by you.");
        }
        recordActivity(payload.sessionId, { message: "Response stopped by you", level: "info" });
      });

      const sessionUpdatedListener = await listen<SessionUpdatedPayload>(
        "miyori:session-updated",
        ({ payload }) => {
          const session = normalizeSession(payload?.session);
          if (!session) return;
          setSessions((current) => sortSessions(upsertSession(current, session)));
        },
      );

      const all = [
        streamListener,
        updateListener,
        permissionListener,
        errorListener,
        finishedListener,
        cancelledListener,
        sessionUpdatedListener,
      ];
      if (disposed) all.forEach((unlisten) => unlisten());
      else unlisteners.push(...all);
    };

    void attach().catch((error: unknown) => {
      if (!disposed) setNotice(`Could not subscribe to Goose events: ${errorMessage(error)}`);
    });

    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, [completeRun, recordActivity, refreshGoose, refreshSessions]);

  useEffect(() => {
    if (permissionRequest) permissionDialogRef.current?.focus();
  }, [permissionRequest]);

  const createSession = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Choose a workspace for a new Miyori session",
      });
      if (typeof selected !== "string" || !selected.trim()) return;
      if (!isAbsoluteWorkspace(selected)) {
        setNotice("Choose an absolute folder path for the new session.");
        return;
      }
      if (!goose?.available) {
        setNotice(goose?.message ?? "Goose was not found. Install it or set GOOSE_BINARY before creating a session.");
        return;
      }

      setLoadingSessions(true);
      const raw = await invoke<unknown>("create_session", { workspace: selected.trim() });
      const session = normalizeSession(raw);
      if (!session) throw new Error("The backend did not return a session summary");

      setSessions((current) => sortSessions(upsertSession(current, session)));
      await selectSession(session);
      setNotice(null);
    } catch (error) {
      setNotice(`Could not create the session: ${errorMessage(error)}`);
    } finally {
      setLoadingSessions(false);
    }
  };

  const closeSession = async (session: SessionSummary) => {
    if (runningIdRef.current === session.sessionId) {
      setNotice("Stop the active response before closing this session.");
      return;
    }

    try {
      await invoke("close_session", { sessionId: session.sessionId });
      const remaining = sessionsRef.current.filter((item) => item.sessionId !== session.sessionId);
      sessionsRef.current = remaining;
      setSessions(remaining);

      setTranscripts((current) => {
        const next = { ...current };
        delete next[session.sessionId];
        return next;
      });
      setActivity((current) => {
        const next = { ...current };
        delete next[session.sessionId];
        return next;
      });
      delete assistantIdsRef.current[session.sessionId];

      if (selectedIdRef.current === session.sessionId) {
        const next = sortSessions(remaining)[0];
        if (next) await selectSession(next);
        else {
          selectedIdRef.current = null;
          setSelectedSessionId(null);
          setDraft("");
          setPermissionRequest(null);
        }
      }
    } catch (error) {
      setNotice(`Could not close the session: ${errorMessage(error)}`);
    }
  };

  const send = async () => {
    const prompt = draft.trim();
    const session = sessionsRef.current.find((item) => item.sessionId === selectedIdRef.current);
    if (!prompt || !session || runningIdRef.current || permissionRequest) return;

    if (!goose?.available) {
      setNotice(goose?.message ?? "Goose CLI was not found. Install Goose or set GOOSE_BINARY, then refresh.");
      return;
    }
    if (!session.workspace.trim() || !isAbsoluteWorkspace(session.workspace)) {
      setNotice("This session needs an absolute workspace folder before Goose can run.");
      return;
    }

    const assistantId = crypto.randomUUID();
    assistantIdsRef.current[session.sessionId] = assistantId;
    setTranscripts((current) =>
      appendMessages(current, session.sessionId, [
        makeMessage("user", prompt),
        makeMessage("assistant", "", assistantId),
      ]),
    );
    setDraft("");
    setNotice(null);
    setCancelledAt((current) => {
      const next = { ...current };
      delete next[session.sessionId];
      return next;
    });
    runningIdRef.current = session.sessionId;
    setRunningSessionId(session.sessionId);
    recordActivity(session.sessionId, { message: "Connecting to Goose", level: "info" });

    try {
      await invoke("run_prompt", { sessionId: session.sessionId, prompt });
    } catch (error) {
      setNotice(`Could not send the prompt: ${errorMessage(error)}`);
      completeRun(session.sessionId);
      recordActivity(session.sessionId, { message: "Prompt failed to start", level: "error" });
    }
  };

  const stop = async () => {
    const sessionId = runningIdRef.current;
    if (!sessionId) {
      setNotice("There is no active response to stop.");
      return;
    }

    recordActivity(sessionId, { message: "Stopping response", level: "info" });
    try {
      const stopped = await invoke<boolean>("cancel_prompt");
      if (!stopped) setNotice("No active Goose request was found to cancel.");
    } catch (error) {
      setNotice(`Could not stop the response: ${errorMessage(error)}`);
    }
  };

  const answerPermission = async (option: PermissionOption) => {
    if (!permissionRequest || resolvingPermission) return;
    const { sessionId, requestId } = permissionRequest;
    const label = displayPermissionLabel(option);
    setResolvingPermission(true);
    try {
      await invoke("resolve_permission", { requestId, optionId: option.optionId });
      recordActivity(sessionId, {
        message: `Permission answered: ${label}`,
        level: permissionOptionTone(option) === "danger" ? "error" : "success",
      });
      setPermissionRequest(null);
      permissionSessionRef.current = null;
      setNotice(null);
    } catch (error) {
      setNotice(`Could not send your permission choice: ${errorMessage(error)}`);
    } finally {
      setResolvingPermission(false);
    }
  };

  const handleComposerKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void send();
    }
  };

  const gooseReady = goose?.available === true;
  const orderedSessions = sortSessions(sessions);
  const visibleSessions = filterSessions(orderedSessions, sessionQuery);
  const selectedSession = orderedSessions.find((item) => item.sessionId === selectedSessionId) ?? null;
  const messages = selectedSessionId ? transcripts[selectedSessionId] ?? [] : [];
  const visibleActivity = selectedSessionId ? activity[selectedSessionId] ?? [] : [];
  const streaming = Boolean(runningSessionId && runningSessionId === selectedSessionId);
  const stoppedAt = selectedSessionId ? cancelledAt[selectedSessionId] : undefined;

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand-lockup">
          <div className="brand-mark"><span>月</span></div>
          <div className="brand-copy"><strong>miyori</strong><span>YOUR AI COMPANION</span></div>
          <button className="icon-button sidebar-more" aria-label="More options"><MoreHorizontal size={18} /></button>
        </div>

        <button className="new-chat-button" onClick={() => void createSession()} disabled={loadingSessions}>
          <Plus size={17} /> <span>New session</span> <kbd>⌘ K</kbd>
        </button>

        <div className="nav-section-label">WORKSPACE</div>
        <nav className="primary-nav" aria-label="Main navigation">
          <button className="nav-item active"><MessageCircle size={17} /><span>Chat</span><span className="nav-indicator" /></button>
          <button className="nav-item" disabled title="Coming after the agent session milestone"><Bot size={17} /><span>Agents</span><span className="soon-label">SOON</span></button>
          <button className="nav-item" onClick={() => setShowCompanionLibrary(true)}><WandSparkles size={17} /><span>Companions</span></button>
          <button className="nav-item" disabled title="Coming in a later milestone"><Layers3 size={17} /><span>Skills & tools</span><span className="soon-label">SOON</span></button>
        </nav>

        <div className="nav-section-label recent-label">SESSIONS</div>
        {orderedSessions.length > 0 && (
          <input
            className="session-filter"
            value={sessionQuery}
            onChange={(event) => setSessionQuery(event.target.value)}
            placeholder="Filter sessions"
            aria-label="Filter sessions"
          />
        )}
        <div className="session-list" role="list" aria-label="Goose sessions">
          {visibleSessions.length === 0 ? (
            <div className="empty-recents"><span className="empty-dot" />{orderedSessions.length ? "No sessions match that filter." : "Choose a folder to start a session."}</div>
          ) : (
            visibleSessions.map((session) => {
              const isSelected = session.sessionId === selectedSessionId;
              return (
                <div className={`session-row ${isSelected ? "selected" : ""}`} role="listitem" key={session.sessionId}>
                  <button
                    className="session-select"
                    onClick={() => void selectSession(session)}
                    aria-current={isSelected ? "true" : undefined}
                  >
                    <span className="session-title">{session.label}</span>
                    <span className="session-workspace">{session.workspace || "No workspace"}</span>
                    {session.gooseSessionId && <span className="session-goose-id">Goose {truncateMiddle(session.gooseSessionId, 16)}</span>}
                    {session.error && <span className="session-error">{session.error}</span>}
                  </button>
                  <button
                    className="icon-button tiny session-close"
                    onClick={() => void closeSession(session)}
                    disabled={runningSessionId === session.sessionId}
                    aria-label={`Close ${session.label}`}
                    title="Close session"
                  >
                    <X size={13} />
                  </button>
                </div>
              );
            })
          )}
        </div>

        <div className="sidebar-bottom">
          <div className="engine-card">
            <div className="engine-card-top"><span className={`status-dot ${gooseReady ? "online" : goose ? "offline" : ""}`} /><span>GOOSE ENGINE</span><button className="icon-button tiny" onClick={() => void refreshGoose()} aria-label="Refresh Goose status"><Activity size={14} /></button></div>
            <strong>{goose ? (gooseReady ? "Ready to connect" : "Not connected") : "Checking engine"}</strong>
            <p>{goose?.message ?? "Detecting the local Goose CLI"}</p>
          </div>
          <button className="nav-item settings-item" disabled title="Settings are coming in a later milestone"><Settings2 size={17} /><span>Settings</span></button>
          <div className="profile-row"><div className="profile-avatar">J</div><div className="profile-meta"><strong>Local workspace</strong><span>Personal edition</span></div><ChevronDown size={15} className="muted-icon" /></div>
        </div>
      </aside>

      <main className="main-area">
        <header className="topbar">
          <div className="breadcrumb"><span>Session</span><span className="breadcrumb-separator">/</span><strong>{selectedSession?.label ?? "No session selected"}</strong></div>
          <div className="topbar-actions">
            <div className="privacy-chip"><ShieldCheck size={13} /><span>LOCAL-FIRST</span></div>
            <button className="icon-button" aria-label="Help"><CircleHelp size={17} /></button>
            <button className="icon-button" aria-label="More"><MoreHorizontal size={18} /></button>
          </div>
        </header>

        <div className="chat-page">
          <div className="chat-scroll">
            {messages.length === 0 && (
              <section className="welcome-section">
                <div className="companion-orb-wrap">
                  <div className="orb-glow" />
                  <div className="companion-orb"><div className="orb-spark spark-one" /><div className="orb-spark spark-two" /><div className="orb-moon">月</div><div className="orb-ring ring-one" /><div className="orb-ring ring-two" /></div>
                  <span className="orbit-star star-a">✦</span><span className="orbit-star star-b">✧</span>
                </div>
                <div className="eyebrow"><span className="eyebrow-line" />YOUR COMPANION, YOUR WORLD<span className="eyebrow-line" /></div>
                <h1>Make room for <em>possibility.</em></h1>
                <p className="welcome-copy">A thoughtful companion, powered by Goose.<br />Choose a workspace, keep the conversation going, and stay in control of every tool.</p>
              </section>
            )}

            {selectedSession && messages.length > 0 && (
              <section className="conversation" aria-live="polite" aria-label="Conversation transcript">
                {messages.map((message, index) => {
                  const isTyping = streaming && index === messages.length - 1 && message.role === "assistant" && !message.content;
                  return (
                    <article className={`message-row ${message.role}`} key={message.id}>
                      {message.role === "assistant" && <div className="message-avatar">月</div>}
                      <div className={`message-content ${message.role}`}>
                        <div className="message-author">{message.role === "assistant" ? "MIYORI" : "YOU"}</div>
                        <p>{isTyping ? <span className="typing-indicator"><i /><i /><i /></span> : message.content}</p>
                      </div>
                    </article>
                  );
                })}
              </section>
            )}

            {selectedSession && visibleActivity.length > 0 && (
              <section className="activity-feed" aria-label="Agent activity" aria-live="polite">
                <div className="activity-feed-label">AGENT ACTIVITY</div>
                {visibleActivity.map((item) => (
                  <div className={`activity-entry ${item.level}`} key={item.id}>
                    <span className="activity-entry-dot" />
                    <span>{item.message}</span>
                  </div>
                ))}
              </section>
            )}

            {loadingTranscript && selectedSession && <div className="transcript-status">Loading transcript…</div>}
          </div>

          <div className="composer-dock">
            {notice && <div className="notice-banner" role="status"><span>{notice}</span><button className="icon-button tiny" onClick={() => setNotice(null)} aria-label="Dismiss notice"><X size={14} /></button></div>}
            {goose && !gooseReady && (
              <div className="connect-banner"><div className="connect-icon"><Gauge size={17} /></div><div><strong>Goose isn't connected yet</strong><span>{goose.message}</span></div><button onClick={() => void refreshGoose()}>Check again</button></div>
            )}
            <div className="workspace-picker">
              <div className="workspace-label"><FolderOpen size={14} /><span>WORKSPACE</span></div>
              <button className={`workspace-select ${selectedSession?.workspace ? "selected" : ""}`} onClick={() => void createSession()}>
                <span>{selectedSession?.workspace || "Choose a folder to start a session"}</span>
                <FolderOpen size={15} />
              </button>
            </div>
            <div className="composer">
              <textarea
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={handleComposerKeyDown}
                placeholder={selectedSession ? "Message Miyori..." : "Create or select a session to begin"}
                rows={1}
                disabled={!selectedSession || streaming || Boolean(permissionRequest)}
                aria-label="Message Miyori"
              />
              <div className="composer-toolbar">
                <div className="composer-tools"><button className="tool-button" disabled title="Attachments are coming soon"><Paperclip size={16} /></button><button className="tool-button mode-button" disabled title="Agent modes are coming soon"><Sparkles size={15} /><span>Goose agent</span><ChevronDown size={13} /></button></div>
                <div className="composer-right">
                  {stoppedAt && !streaming && <span className="stopped-label">Stopped</span>}
                  <span className="send-hint">Enter to send · Shift + Enter for new line</span>
                  <button
                    className="send-button"
                    onClick={() => void (streaming ? stop() : send())}
                    disabled={!streaming && (!draft.trim() || !selectedSession || Boolean(permissionRequest))}
                    aria-label={streaming ? "Stop response" : "Send message"}
                  >
                    {streaming ? <Square size={13} fill="currentColor" /> : <ArrowUp size={18} />}
                  </button>
                </div>
              </div>
            </div>
            <div className="composer-footnote"><ShieldCheck size={12} /><span>The selected folder sets Goose’s working directory. It is not an OS sandbox. Goose tools inherit the access granted to the Goose process.</span></div>
          </div>
        </div>

        <footer className="statusbar"><div><span className={`status-dot ${gooseReady ? "online" : goose ? "offline" : ""}`} />{gooseReady ? "Goose detected" : "Waiting for Goose"}<span className="status-divider">·</span>{runningSessionId ? "Request running" : "Ready"}</div><div><AudioLines size={13} /> Voice coming later <span className="status-divider">·</span><Command size={12} /> Shortcuts</div></footer>
      </main>

      {showCompanionLibrary && <CompanionLibrary onClose={() => setShowCompanionLibrary(false)} />}

      {permissionRequest && (
        <div className="modal-backdrop">
          <div className="permission-dialog" role="dialog" aria-modal="true" aria-labelledby="permission-title" ref={permissionDialogRef} tabIndex={-1}>
            <div className="permission-header">
              <div className="permission-badge"><ShieldCheck size={18} /></div>
              <div>
                <div className="permission-eyebrow">TOOL PERMISSION</div>
                <h2 id="permission-title">{permissionRequest.title}</h2>
              </div>
            </div>
            <p className="permission-detail">{permissionRequest.detail}</p>
            <div className="permission-options">
              {permissionRequest.options.length > 0 ? (
                permissionRequest.options.map((option) => (
                  <button
                    key={option.optionId}
                    className={`permission-option ${permissionOptionTone(option)}`}
                    onClick={() => void answerPermission(option)}
                    disabled={resolvingPermission}
                  >
                    {displayPermissionLabel(option)}
                  </button>
                ))
              ) : (
                <p className="permission-empty">No approval choices were provided. Miyori will not approve anything automatically.</p>
              )}
            </div>
            {permissionRequest.options.length === 0 && (
              <button className="permission-secondary" onClick={() => { setPermissionRequest(null); permissionSessionRef.current = null; }}>Dismiss</button>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
