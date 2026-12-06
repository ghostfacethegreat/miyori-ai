import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from "react";
import {
  UNAUTHORIZED_EVENT,
  invoke,
  isBrowser,
  listen,
  open,
  pickFile,
  setServerToken,
} from "./lib/bridge";
import CompanionLibrary from "./components/CompanionLibrary";
import AgentSettingsModal from "./components/AgentSettingsModal";
import VrmStudio from "./components/VrmStudio";
import CompanionStage from "./components/CompanionStage";
import StudioPanel, { type StudioTab } from "./components/StudioPanel";
import {
  readStageBackground,
  writeStageBackground,
  type StageBackgroundId,
} from "./lib/stageBackgrounds";
import {
  Activity,
  ArrowUp,
  AudioLines,
  Bot,
  Box,
  Camera,
  ChevronDown,
  CircleHelp,
  Command,
  Cpu,
  FolderOpen,
  Gauge,
  Heart,
  KeyRound,
  Layers3,
  MessageCircle,
  Mic,
  MicOff,
  Moon,
  Paperclip,
  Plus,
  Settings2,
  ShieldCheck,
  Sparkles,
  Square,
  Sun,
  WandSparkles,
  Volume2,
  VolumeX,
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
  AgentRuntimeSettings,
  CompanionProfile,
  LocalRuntimeStatus,
} from "./lib/types";
import { isLocalCompanionSession } from "./lib/types";
import { expressionForText, isVrmAssetPath, type VrmExpressionPreset } from "./lib/vrm";
import {
  createSpeechRecognition,
  speechRecognitionSupported,
  transcriptFromEvent,
  type SpeechRecognitionLike,
} from "./lib/speech";
import {
  applyTheme,
  nextTheme,
  readStoredTheme,
  storeTheme,
  type MiyoriTheme,
} from "./lib/theme";

type AttachedImage = { id: string; name: string; dataUrl: string };

const MAX_ATTACHED_IMAGES = 4;

/** Reads an image file as a bounded-size JPEG data URL for vision turns. */
async function fileToImageDataUrl(file: File): Promise<string> {
  const bitmap = await createImageBitmap(file).catch(() => null);
  if (!bitmap) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(reader.error ?? new Error("Could not read the image."));
      reader.readAsDataURL(file);
    });
  }
  const scale = Math.min(1, 1280 / Math.max(bitmap.width, bitmap.height));
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * scale));
  canvas.height = Math.max(1, Math.round(bitmap.height * scale));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Image conversion is not available in this browser.");
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  return canvas.toDataURL("image/jpeg", 0.82);
}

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
  const [showAgentSettings, setShowAgentSettings] = useState(false);
  const [showVrmStudio, setShowVrmStudio] = useState(false);
  const [showStudio, setShowStudio] = useState<StudioTab | null>(null);
  const [selectedAgentId, setSelectedAgentId] = useState<string | null>(null);
  const [agentSettings, setAgentSettings] = useState<AgentRuntimeSettings | null>(null);
  const [activeCompanion, setActiveCompanion] = useState<CompanionProfile | null>(null);
  const [speakingMessageId, setSpeakingMessageId] = useState<string | null>(null);
  const [avatarExpression, setAvatarExpression] = useState<VrmExpressionPreset>("neutral");
  const [stageBackground, setStageBackground] = useState<StageBackgroundId>(() => readStageBackground());
  const [showCompanionStage, setShowCompanionStage] = useState(true);
  const [localRuntime, setLocalRuntime] = useState<LocalRuntimeStatus | null>(null);
  const [startingLocal, setStartingLocal] = useState(false);
  const [selectedModel, setSelectedModel] = useState<string | null>(null);
  const [autoSpeak, setAutoSpeak] = useState(false);
  const [finishedSessionId, setFinishedSessionId] = useState<string | null>(null);
  const activeSpeechIdRef = useRef<string | null>(null);
  const autoSpeakRef = useRef(false);
  const selectedIdRef = useRef<string | null>(null);
  const runningIdRef = useRef<string | null>(null);
  const sessionsRef = useRef<SessionSummary[]>([]);
  const transcriptsRef = useRef<Record<string, ChatMessage[]>>({});
  const assistantIdsRef = useRef<Record<string, string>>({});
  const transcriptRequestRef = useRef(0);
  const permissionSessionRef = useRef<string | null>(null);
  const permissionDialogRef = useRef<HTMLDivElement>(null);
  const [showTokenPrompt, setShowTokenPrompt] = useState(false);
  const [tokenDraft, setTokenDraft] = useState("");
  const [tokenPromptDismissed, setTokenPromptDismissed] = useState(false);
  const [attachedImages, setAttachedImages] = useState<AttachedImage[]>([]);
  const [showHelp, setShowHelp] = useState(false);
  const [showCamera, setShowCamera] = useState(false);
  const composerRef = useRef<HTMLTextAreaElement | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const cameraStreamRef = useRef<MediaStream | null>(null);
  const [theme, setTheme] = useState<MiyoriTheme>(() => readStoredTheme());
  const [speechSupported] = useState(() => speechRecognitionSupported());
  const [voiceListening, setVoiceListening] = useState(false);
  const [handsFree, setHandsFree] = useState(false);
  const [interimTranscript, setInterimTranscript] = useState("");
  const recognitionRef = useRef<SpeechRecognitionLike | null>(null);
  const listeningRef = useRef(false);
  const handsFreeRef = useRef(false);
  const resumeListeningRef = useRef(false);
  const autoSendTimerRef = useRef<number | null>(null);
  const sendRef = useRef<(() => Promise<void>) | null>(null);

  // When the server runs with MIYORI_SERVER_TOKEN, API calls answer 401
  // until the browser has the token. Offer the prompt once per dismissal.
  useEffect(() => {
    if (!isBrowser) return;
    const onUnauthorized = () => {
      if (!tokenPromptDismissed) setShowTokenPrompt(true);
    };
    window.addEventListener(UNAUTHORIZED_EVENT, onUnauthorized);
    return () => window.removeEventListener(UNAUTHORIZED_EVENT, onUnauthorized);
  }, [tokenPromptDismissed]);

  // ⌘K / Ctrl+K focuses the composer (the hint on the New chat button).
  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setShowStudio(null);
        composerRef.current?.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Camera preview for image capture; tracks stop whenever it closes.
  useEffect(() => {
    if (!showCamera) return;
    let cancelled = false;
    navigator.mediaDevices
      .getUserMedia({ video: true })
      .then((stream) => {
        if (cancelled) {
          stream.getTracks().forEach((track) => track.stop());
          return;
        }
        cameraStreamRef.current = stream;
        if (videoRef.current) videoRef.current.srcObject = stream;
      })
      .catch(() => {
        setNotice("Camera access was denied, so nothing was captured. You can still attach an image file.");
        setShowCamera(false);
      });
    return () => {
      cancelled = true;
      cameraStreamRef.current?.getTracks().forEach((track) => track.stop());
      cameraStreamRef.current = null;
    };
  }, [showCamera]);

  useEffect(() => {
    applyTheme(theme);
    storeTheme(theme);
  }, [theme]);

  useEffect(() => {
    sessionsRef.current = sessions;
  }, [sessions]);

  useEffect(() => {
    transcriptsRef.current = transcripts;
  }, [transcripts]);

  useEffect(() => {
    setAvatarExpression("neutral");
  }, [activeCompanion?.id]);

  useEffect(() => {
    autoSpeakRef.current = autoSpeak;
  }, [autoSpeak]);

  useEffect(() => {
    const models = localRuntime?.models ?? [];
    if (models.length === 0) {
      setSelectedModel(null);
      return;
    }
    setSelectedModel((current) =>
      current && models.some((model) => model.name === current)
        ? current
        : localRuntime?.recommendedModel ?? models[0]?.name ?? null,
    );
  }, [localRuntime]);

  useEffect(() => {
    writeStageBackground(stageBackground);
  }, [stageBackground]);

  const refreshActiveCompanion = useCallback(async () => {
    const profile = await invoke<CompanionProfile | null>("get_active_companion_profile");
    setActiveCompanion(profile);
  }, []);

  const useCompanion = async (profile: CompanionProfile | null) => {
    try {
      const selected = await invoke<CompanionProfile | null>("set_active_companion_profile", {
        profileId: profile?.id ?? null,
      });
      setActiveCompanion(selected);
      setShowCompanionLibrary(false);
      setNotice(
        selected
          ? `${selected.name} is now your active companion. Their profile context will accompany each message.`
          : "Companion personalization is off. New messages will use the prompt you write.",
      );
    } catch (error) {
      setNotice(`Could not update the active companion: ${errorMessage(error)}`);
    }
  };

  const refreshGoose = useCallback(async () => {
    try {
      const [status, settings] = await Promise.all([
        invoke<GooseStatus>("detect_goose"),
        invoke<AgentRuntimeSettings>("get_agent_settings"),
      ]);
      setGoose(status);
      setAgentSettings(settings);
    } catch (error) {
      setGoose({
        available: false,
        executablePath: null,
        version: null,
        message: errorMessage(error),
        mode: "remote",
        endpoint: null,
        workspace: "/workspace",
      });
    }
  }, []);

  const refreshLocalRuntime = useCallback(async () => {
    try {
      const status = await invoke<LocalRuntimeStatus>("detect_local_runtime");
      setLocalRuntime(status);
    } catch (error) {
      setLocalRuntime({
        available: false,
        baseUrl: "",
        models: [],
        recommendedModel: null,
        message: errorMessage(error),
      });
    }
  }, []);

  const startLocalRuntime = useCallback(async () => {
    setStartingLocal(true);
    setNotice(null);
    try {
      const status = await invoke<LocalRuntimeStatus>("start_local_runtime");
      setLocalRuntime(status);
      setNotice(
        status.available
          ? `${status.message} No account or API key needed.`
          : status.message,
      );
    } catch (error) {
      setNotice(errorMessage(error));
    } finally {
      setStartingLocal(false);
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
    void refreshLocalRuntime();
    void refreshSessions();
    void refreshActiveCompanion().catch((error: unknown) => {
      setNotice(`Could not load the active companion: ${errorMessage(error)}`);
    });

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
        setFinishedSessionId(payload.sessionId);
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
  }, [completeRun, recordActivity, refreshActiveCompanion, refreshGoose, refreshLocalRuntime, refreshSessions]);

  useEffect(() => {
    if (permissionRequest) permissionDialogRef.current?.focus();
  }, [permissionRequest]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void listen<{ speechId: string }>("miyori:system_speech_finished", (event) => {
      if (activeSpeechIdRef.current === event.payload.speechId) {
        activeSpeechIdRef.current = null;
        setSpeakingMessageId(null);
        maybeResumeListening();
      }
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });
    return () => {
      active = false;
      unlisten?.();
      void invoke("stop_system_speech").catch(() => undefined);
    };
  }, []);

  const speakMessage = async (message: ChatMessage) => {
    if (!message.content.trim()) return;
    try {
      if (speakingMessageId === message.id) {
        await invoke("stop_system_speech");
        activeSpeechIdRef.current = null;
        setSpeakingMessageId(null);
        return;
      }
      const speechId = crypto.randomUUID();
      activeSpeechIdRef.current = speechId;
      setSpeakingMessageId(message.id);
      await invoke("speak_system_text", {
        speechId,
        text: message.content,
        voiceId: activeCompanion?.voiceId ?? undefined,
      });
    } catch (error) {
      activeSpeechIdRef.current = null;
      setSpeakingMessageId(null);
      setNotice("Could not start the built-in system voice: " + errorMessage(error));
    }
  };

  const addAttachedImage = (image: AttachedImage) => {
    setAttachedImages((current) =>
      current.length >= MAX_ATTACHED_IMAGES ? current : [...current, image],
    );
  };

  const attachImage = async () => {
    const file = await pickFile("image/*");
    if (!file) return;
    if (attachedImages.length >= MAX_ATTACHED_IMAGES) {
      setNotice(`At most ${MAX_ATTACHED_IMAGES} images can be attached to one message.`);
      return;
    }
    try {
      const dataUrl = await fileToImageDataUrl(file);
      addAttachedImage({ id: crypto.randomUUID(), name: file.name, dataUrl });
    } catch {
      setNotice("Could not read that image in this browser.");
    }
  };

  const captureFromCamera = () => {
    const video = videoRef.current;
    if (!video || video.videoWidth === 0) return;
    const scale = Math.min(1, 1280 / Math.max(video.videoWidth, video.videoHeight));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(video.videoWidth * scale));
    canvas.height = Math.max(1, Math.round(video.videoHeight * scale));
    const context = canvas.getContext("2d");
    if (!context) return;
    context.drawImage(video, 0, 0, canvas.width, canvas.height);
    addAttachedImage({
      id: crypto.randomUUID(),
      name: "Camera photo",
      dataUrl: canvas.toDataURL("image/jpeg", 0.82),
    });
    setShowCamera(false);
  };

  const clearAutoSendTimer = () => {
    if (autoSendTimerRef.current !== null) {
      window.clearTimeout(autoSendTimerRef.current);
      autoSendTimerRef.current = null;
    }
  };

  const scheduleAutoSend = () => {
    if (!handsFreeRef.current) return;
    clearAutoSendTimer();
    autoSendTimerRef.current = window.setTimeout(() => {
      autoSendTimerRef.current = null;
      if (!runningIdRef.current) void sendRef.current?.();
    }, 1100);
  };

  /** Restarts a hands-free microphone paused for a turn, once quiet. */
  const maybeResumeListening = () => {
    if (
      !listeningRef.current ||
      !handsFreeRef.current ||
      !resumeListeningRef.current ||
      activeSpeechIdRef.current
    ) {
      return;
    }
    resumeListeningRef.current = false;
    try {
      recognitionRef.current?.start();
    } catch {
      // Already running; the next onend will sort it out.
    }
  };

  const startListening = () => {
    if (!speechRecognitionSupported()) {
      setNotice(
        "This browser has no speech recognition. Chrome and Edge support the microphone button; typing always works.",
      );
      return;
    }
    // Barge-in: talking asks the companion to stop speaking first.
    void invoke("stop_system_speech").catch(() => undefined);
    activeSpeechIdRef.current = null;
    setSpeakingMessageId(null);
    recognitionRef.current?.abort();

    const recognition = createSpeechRecognition();
    if (!recognition) return;
    recognitionRef.current = recognition;
    recognition.onresult = (event) => {
      const { finalText, interimText } = transcriptFromEvent(event);
      setInterimTranscript(interimText);
      if (finalText) {
        setDraft((current) => (current.trim() ? `${current.trim()} ${finalText}` : finalText));
        scheduleAutoSend();
      }
    };
    recognition.onerror = (event) => {
      setInterimTranscript("");
      if (event.error === "not-allowed" || event.error === "service-not-allowed") {
        setNotice("Microphone permission was denied. Allow it in the browser to talk to Miyori.");
        listeningRef.current = false;
        setVoiceListening(false);
      } else if (event.error !== "aborted" && event.error !== "no-speech") {
        setNotice(`Speech recognition stopped (${event.error}).`);
      }
    };
    recognition.onend = () => {
      setInterimTranscript("");
      if (!listeningRef.current || recognitionRef.current !== recognition) return;
      if (handsFreeRef.current) {
        // Keep the loop alive across silence, except mid-turn (resumed by
        // maybeResumeListening once the reply and speech are done).
        if (!runningIdRef.current && !resumeListeningRef.current) {
          try {
            recognition.start();
          } catch {
            // Already started.
          }
        }
      } else {
        listeningRef.current = false;
        setVoiceListening(false);
      }
    };
    try {
      recognition.start();
    } catch {
      return;
    }
    listeningRef.current = true;
    setVoiceListening(true);
  };

  const stopListening = () => {
    listeningRef.current = false;
    resumeListeningRef.current = false;
    setVoiceListening(false);
    setInterimTranscript("");
    clearAutoSendTimer();
    recognitionRef.current?.stop();
    recognitionRef.current = null;
  };

  const toggleListening = () => {
    if (listeningRef.current) stopListening();
    else startListening();
  };

  const toggleHandsFree = () => {
    const next = !handsFreeRef.current;
    handsFreeRef.current = next;
    setHandsFree(next);
    if (next && !listeningRef.current) startListening();
    if (!next) clearAutoSendTimer();
  };

  useEffect(
    () => () => {
      clearAutoSendTimer();
      recognitionRef.current?.abort();
      recognitionRef.current = null;
    },
    [],
  );

  useEffect(() => {
    if (!finishedSessionId) return;
    const sessionId = finishedSessionId;
    setFinishedSessionId(null);
    const messages = transcriptsRef.current[sessionId] ?? [];
    const last = [...messages].reverse().find(
      (message) => message.role === "assistant" && message.content.trim(),
    );
    if (last) {
      // The avatar reacts to the reply it just gave.
      setAvatarExpression(expressionForText(last.content));
      if (autoSpeakRef.current) void speakMessage(last);
    }
    maybeResumeListening();
  }, [finishedSessionId, speakMessage]);

  const createSession = async (): Promise<SessionSummary | null> => {
    try {
      if (!goose?.available) {
        setNotice(
          goose?.message ??
            "Connect a remote Goose server to start cloud chat. Local Goose is an optional runtime in Settings.",
        );
        setShowAgentSettings(true);
        return null;
      }

      let workspace = "";
      if (goose.mode === "remote") {
        workspace = (agentSettings?.workspace || goose.workspace || "/workspace").trim();
        if (!workspace.startsWith("/")) {
          setNotice("The remote workspace must be an absolute path on the agent server. Update it in Settings.");
          return null;
        }
      } else {
        const selected = await open({
          directory: true,
          multiple: false,
          title: "Choose a local workspace for a new Miyori session",
        });
        if (typeof selected !== "string" || !selected.trim()) return null;
        if (!isAbsoluteWorkspace(selected)) {
          setNotice("Choose an absolute folder path for the new session.");
          return null;
        }
        workspace = selected.trim();
      }

      setLoadingSessions(true);
      const raw = await invoke<unknown>("create_session", { workspace });
      const session = normalizeSession(raw);
      if (!session) throw new Error("The backend did not return a session summary");

      setSessions((current) => sortSessions(upsertSession(current, session)));
      await selectSession(session);
      setNotice(null);
      return session;
    } catch (error) {
      setNotice(`Could not create the session: ${errorMessage(error)}`);
      return null;
    } finally {
      setLoadingSessions(false);
    }
  };

  const createLocalSession = async (): Promise<SessionSummary | null> => {
    try {
      const raw = await invoke<unknown>("create_companion_session");
      const session = normalizeSession(raw);
      if (!session) throw new Error("The backend did not return a companion session");

      setSessions((current) => sortSessions(upsertSession(current, session)));
      await selectSession(session);
      setNotice(null);
      return session;
    } catch (error) {
      setNotice(`Could not start the on-device companion chat: ${errorMessage(error)}`);
      return null;
    }
  };

  const createProviderSession = async (connectionId: string) => {
    try {
      const raw = await invoke<unknown>("create_session", {
        workspace: `provider://${connectionId}`,
        title: "Provider chat",
      });
      const session = normalizeSession(raw);
      if (!session) throw new Error("The backend did not return a session summary");
      setSessions((current) => sortSessions(upsertSession(current, session)));
      setShowAgentSettings(false);
      await selectSession(session);
      setNotice("This conversation is using your configured model provider.");
    } catch (error) {
      setNotice(`Could not start the provider chat: ${errorMessage(error)}`);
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
    const prompt =
      draft.trim() ||
      (attachedImages.length > 0 ? "Please look at the attached image." : "");
    if (!prompt || runningIdRef.current || permissionRequest) return;
    const images = attachedImages.map((image) => image.dataUrl);

    let session = sessionsRef.current.find((item) => item.sessionId === selectedIdRef.current) ?? null;
    if (!session) {
      session = goose?.available ? await createSession() : localRuntime?.available ? await createLocalSession() : null;
      if (!session) {
        if (!goose?.available && !localRuntime?.available) {
          setNotice(
            localRuntime?.message ??
              "Start the on-device companion model or connect an agent before chatting.",
          );
          setShowAgentSettings(true);
        }
        return;
      }
    }

    const local = isLocalCompanionSession(session);
    const direct = local || session.workspace.startsWith("provider://");
    if (images.length > 0 && !direct) {
      setNotice("Image attachments need an on-device or provider chat. Start a new chat to send them.");
      return;
    }
    if (!direct && !goose?.available) {
      setNotice(goose?.message ?? "Goose CLI was not found. Install Goose or set GOOSE_BINARY, then refresh.");
      return;
    }
    if (!direct && (!session.workspace.trim() || !isAbsoluteWorkspace(session.workspace))) {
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
    setAttachedImages([]);
    setNotice(null);
    setCancelledAt((current) => {
      const next = { ...current };
      delete next[session.sessionId];
      return next;
    });
    runningIdRef.current = session.sessionId;
    setRunningSessionId(session.sessionId);
    if (listeningRef.current) {
      // Pause the microphone while the companion answers so it does not
      // transcribe its own voice; hands-free resumes it afterwards.
      resumeListeningRef.current = handsFreeRef.current;
      clearAutoSendTimer();
      recognitionRef.current?.stop();
    }
    recordActivity(session.sessionId, {
      message: local
        ? `Talking with ${activeCompanion?.name ?? "your companion"} on this Mac`
        : direct
          ? "Talking with your configured model provider"
          : "Connecting to Goose",
      level: "info",
    });

    try {
      if (direct) {
        await invoke("run_companion_chat", {
          sessionId: session.sessionId,
          prompt,
          agentId: selectedAgentId,
          // The local model picker only applies to on-device chats; a
          // provider session must use its connection's model.
          model: local ? selectedModel : null,
          images,
        });
      } else {
        await invoke("run_prompt", {
          sessionId: session.sessionId,
          prompt,
          agentId: selectedAgentId,
        });
      }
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
    } finally {
      maybeResumeListening();
    }
  };

  useEffect(() => {
    sendRef.current = send;
  });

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
  const localChatSelected = selectedSession ? isLocalCompanionSession(selectedSession) : false;
  const providerChatSelected = selectedSession?.workspace.startsWith("provider://") ?? false;
  const localModelLabel =
    (selectedModel ?? localRuntime?.recommendedModel)?.split(":")[0] ?? "local model";
  /** True when the composer will talk to the on-device model, whether or not a session exists yet. */
  const onDeviceChat =
    localChatSelected ||
    (!providerChatSelected && !gooseReady && Boolean(localRuntime?.available));
  const messages = selectedSessionId ? transcripts[selectedSessionId] ?? [] : [];
  const visibleActivity = selectedSessionId ? activity[selectedSessionId] ?? [] : [];
  const streaming = Boolean(runningSessionId && runningSessionId === selectedSessionId);
  const stoppedAt = selectedSessionId ? cancelledAt[selectedSessionId] : undefined;
  const activeAvatarPath =
    activeCompanion && isVrmAssetPath(activeCompanion.avatarPath)
      ? activeCompanion.avatarPath
      : null;
  const companionStageVisible = Boolean(
    showCompanionStage &&
      !showCompanionLibrary &&
      !showVrmStudio &&
      !showAgentSettings,
  );

  return (
    <div className="app-shell" data-stage-background={stageBackground}>
      <aside className="sidebar">
        <div className="brand-lockup">
          <div className="brand-mark"><img src="/brand/miyori-badge.png" alt="" /></div>
          <div className="brand-copy"><strong>miyori</strong><span>YOUR AI COMPANION</span></div>
        </div>

        <button className="new-chat-button" onClick={() => void (localRuntime?.available && !goose?.available ? createLocalSession() : createSession())} disabled={loadingSessions}>
          <Plus size={17} /> <span>New chat</span> <kbd>⌘ K</kbd>
        </button>

        <div className="nav-section-label">EXPLORE</div>
        <nav className="primary-nav" aria-label="Main navigation">
          <button className="nav-item active" onClick={() => { setShowStudio(null); composerRef.current?.focus(); }}><MessageCircle size={17} /><span>Chat</span></button>
          <button className="nav-item" onClick={() => setShowStudio("agents")}><Bot size={17} /><span>Agents</span>{selectedAgentId && <span className="nav-indicator" />}</button>
          <button className="nav-item" onClick={() => setShowCompanionLibrary(true)}><WandSparkles size={17} /><span>Companions</span></button>
          <button className="nav-item" onClick={() => setShowVrmStudio(true)}><Box size={17} /><span>VRM Studio</span></button>
          <button className="nav-item" onClick={() => setShowStudio("skills")}><Layers3 size={17} /><span>Skills & memory</span></button>
        </nav>

        <div className="nav-section-label recent-label">YOUR CHATS</div>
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
            <div className="empty-recents"><span className="empty-dot" />{orderedSessions.length ? "No chats match that filter." : "Say hi below to start your first chat."}</div>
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
                    <span className="session-workspace">{isLocalCompanionSession(session) ? "On this Mac" : session.workspace || "No workspace"}</span>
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
            <div className="engine-card-top"><span className={`status-dot ${gooseReady || localRuntime?.available ? "online" : goose ? "offline" : ""}`} /><span>{localRuntime?.available && !gooseReady ? "ON-DEVICE" : goose?.mode === "remote" ? "CLOUD AGENT" : "LOCAL AGENT"}</span><button className="icon-button tiny" onClick={() => { void refreshGoose(); void refreshLocalRuntime(); }} aria-label="Refresh companion status"><Activity size={14} /></button></div>
            <strong>{gooseReady ? (goose.mode === "remote" ? "Cloud agent ready" : "Local Goose ready") : localRuntime?.available ? `${localModelLabel} on this Mac` : goose ? "Not connected yet" : "Checking…"}</strong>
            <p>{gooseReady ? goose?.message : localRuntime?.available ? localRuntime.message : goose?.message ?? "Looking for a local model"}</p>
          </div>
          <button className="nav-item settings-item" onClick={() => setShowAgentSettings(true)}><Settings2 size={17} /><span>Settings</span></button>
          <button type="button" className="profile-row profile-row-button" onClick={() => setShowCompanionLibrary(true)} title="Open the companion library"><div className="profile-avatar"><img src="/brand/miyori-badge.png" alt="" /></div><div className="profile-meta"><strong>{activeCompanion?.name ?? "Miyori"}</strong><span>Your companion</span></div><ChevronDown size={15} className="muted-icon" /></button>
        </div>
      </aside>

      <main className="main-area">
        <header className="topbar">
          <div className="breadcrumb"><span>Chatting with</span><span className="breadcrumb-separator">·</span><strong>{activeCompanion?.name ?? selectedSession?.label ?? "your companion"}</strong></div>
          <div className="topbar-actions">
            <button className="privacy-chip runtime-chip" onClick={() => setShowAgentSettings(true)}><ShieldCheck size={13} /><span>{onDeviceChat ? "ON-DEVICE" : goose?.mode === "remote" ? "CLOUD" : "LOCAL"}</span></button>
            <button className="privacy-chip runtime-chip" onClick={() => setShowCompanionLibrary(true)} title="Choose the companion that personalizes chat"><Heart size={13} /><span>{activeCompanion?.name.toUpperCase() ?? "CHOOSE COMPANION"}</span></button>
            <button
              className="icon-button"
              onClick={() => setShowCompanionStage((value) => !value)}
              aria-label={showCompanionStage ? "Hide companion avatar" : "Show companion avatar"}
              aria-pressed={showCompanionStage}
              title={showCompanionStage ? "Hide companion avatar" : "Show companion avatar"}
            >
              <Box size={17} />
            </button>
            <button
              className="icon-button"
              aria-label={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
              title={theme === "light" ? "Switch to dark theme" : "Switch to light theme"}
              aria-pressed={theme === "light"}
              onClick={() => setTheme((current) => nextTheme(current))}
            >
              {theme === "light" ? <Moon size={17} /> : <Sun size={17} />}
            </button>
            <button className="icon-button" aria-label="Help and shortcuts" onClick={() => setShowHelp(true)}><CircleHelp size={17} /></button>
          </div>
        </header>

        <div className="chat-page">
          <div className="chat-body">
            <div className="chat-scroll">
              {messages.length === 0 && (
                <section className="welcome-section">
                  {!activeAvatarPath && (
                    <div className="companion-orb-wrap">
                      <div className="orb-glow" />
                      <div className="companion-orb"><div className="orb-spark spark-one" /><div className="orb-spark spark-two" /><div className="orb-moon"><img src="/brand/miyori-badge.png" alt="" /></div><div className="orb-ring ring-one" /><div className="orb-ring ring-two" /></div>
                      <span className="orbit-star star-a">✦</span><span className="orbit-star star-b">✧</span>
                    </div>
                  )}
                  <div className="eyebrow"><span className="eyebrow-line" />A LITTLE MOONLIGHT, JUST FOR YOU<span className="eyebrow-line" /></div>
                  <h1>Hey, I'm <em>{activeCompanion?.name ?? "right here"}.</em></h1>
                  <p className="welcome-copy">Tell me about your day, or let's build something together.<br />I'm here to listen, help you focus, and keep you company.</p>
                  <div className="welcome-prompts">
                    {["How was your day?", "Help me focus", "Let's brainstorm"].map((text) => (
                      <button key={text} type="button" onClick={() => setDraft(text)}>
                        {text}
                      </button>
                    ))}
                  </div>
                </section>
              )}

            {selectedSession && messages.length > 0 && (
              <section className="conversation" aria-live="polite" aria-label="Conversation transcript">
                {messages.map((message, index) => {
                  const isTyping = streaming && index === messages.length - 1 && message.role === "assistant" && !message.content;
                  return (
                    <article className={`message-row ${message.role}`} key={message.id}>
                      {message.role === "assistant" && <div className="message-avatar">{activeCompanion?.name.trim() ? activeCompanion.name.trim().charAt(0).toUpperCase() : <img src="/brand/miyori-badge.png" alt="" />}</div>}
                      <div className={`message-content ${message.role}`}>
                        <div className="message-author-line">
                          <div className="message-author">{message.role === "assistant" ? (activeCompanion?.name.toUpperCase() ?? "MIYORI") : "YOU"}</div>
                          {message.role === "assistant" && message.content.trim() && (
                            <button
                              className={"message-speak-button" + (speakingMessageId === message.id ? " active" : "")}
                              onClick={() => void speakMessage(message)}
                              aria-label={`Speak reply from ${activeCompanion?.name ?? "your companion"}`}
                              title="Speak this reply with the built-in system voice (free)"
                              disabled={Boolean(speakingMessageId && speakingMessageId !== message.id)}
                            >
                              <Volume2 size={13} />
                              <span>{speakingMessageId === message.id ? "Playing" : "Speak"}</span>
                            </button>
                          )}
                        </div>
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

            {companionStageVisible && (
              <CompanionStage
                companion={activeCompanion}
                speaking={Boolean(speakingMessageId)}
                expression={avatarExpression}
                background={stageBackground}
                onExpressionChange={setAvatarExpression}
                onBackgroundChange={setStageBackground}
                onOpenStudio={() => setShowVrmStudio(true)}
                onHide={() => setShowCompanionStage(false)}
              />
            )}
          </div>

          <div className="composer-dock">
            {notice && <div className="notice-banner" role="status"><span>{notice}</span><button className="icon-button tiny" onClick={() => setNotice(null)} aria-label="Dismiss notice"><X size={14} /></button></div>}
            {!gooseReady && !providerChatSelected && (
              localRuntime?.available ? (
                <div className="connect-banner local-ready">
                  <div className="connect-icon"><Cpu size={17} /></div>
                  <div>
                    <strong>Chatting on this Mac</strong>
                    <span>{localRuntime.message} Private, free, and no account needed.</span>
                  </div>
                  <button onClick={() => void refreshLocalRuntime()}>Refresh</button>
                </div>
              ) : (
                <div className="connect-banner">
                  <div className="connect-icon"><Gauge size={17} /></div>
                  <div>
                    <strong>Bring your companion to life</strong>
                    <span>{localRuntime?.message ?? goose?.message ?? "Start the local model or connect an agent to begin."}</span>
                  </div>
                  {localRuntime ? (
                    <button onClick={() => void startLocalRuntime()} disabled={startingLocal}>
                      {startingLocal ? "Starting…" : "Start local model"}
                    </button>
                  ) : (
                    <button onClick={() => setShowAgentSettings(true)}>Open settings</button>
                  )}
                </div>
              )
            )}
            <div className="workspace-picker">
              <div className="workspace-label">
                {onDeviceChat ? <Cpu size={14} /> : <FolderOpen size={14} />}
                <span>
                  {providerChatSelected
                    ? "MODEL PROVIDER"
                    : onDeviceChat
                      ? "ON-DEVICE CHAT"
                      : goose?.mode === "remote"
                        ? "SERVER WORKSPACE"
                        : "LOCAL WORKSPACE"}
                </span>
              </div>
              <button
                className={`workspace-select ${selectedSession?.workspace ? "selected" : ""}`}
                onClick={() => {
                  if (providerChatSelected) {
                    setShowAgentSettings(true);
                  } else if (onDeviceChat) {
                    void createLocalSession();
                  } else if (goose?.mode === "remote") {
                    setShowAgentSettings(true);
                  } else {
                    void createSession();
                  }
                }}
              >
                <span>
                  {providerChatSelected
                    ? selectedSession?.label || "Configured provider"
                    : onDeviceChat
                      ? `Private chat · ${localModelLabel} on this Mac`
                      : selectedSession?.workspace ||
                        (goose?.mode === "remote"
                          ? agentSettings?.workspace || "/workspace on agent server"
                          : "Choose a local folder to start a session")}
                </span>
                {onDeviceChat ? <Cpu size={15} /> : <FolderOpen size={15} />}
              </button>
            </div>
            <div className="composer">
              {attachedImages.length > 0 && (
                <div className="attached-images" aria-label="Attached images">
                  {attachedImages.map((image) => (
                    <span className="attached-image" key={image.id}>
                      <img src={image.dataUrl} alt={image.name} />
                      <button
                        type="button"
                        className="attached-image-remove"
                        aria-label={`Remove ${image.name}`}
                        onClick={() => setAttachedImages((current) => current.filter((item) => item.id !== image.id))}
                      >
                        <X size={12} />
                      </button>
                    </span>
                  ))}
                </div>
              )}
              {voiceListening && (
                <div className="listening-chip" role="status">
                  <Mic size={12} />
                  <span>{interimTranscript ? `Listening… “${interimTranscript}”` : "Listening… talk now"}</span>
                </div>
              )}
              <textarea
                ref={composerRef}
                value={draft}
                onChange={(event) => setDraft(event.target.value)}
                onKeyDown={handleComposerKeyDown}
                placeholder={
                  activeCompanion
                    ? `Say something to ${activeCompanion.name}…`
                    : "Say something to your companion…"
                }
                rows={1}
                disabled={streaming || Boolean(permissionRequest)}
                aria-label="Message your companion"
              />
              <div className="composer-toolbar">
                <div className="composer-tools">
                  <button type="button" className="tool-button" onClick={() => void attachImage()} title="Attach an image for a vision-capable model" aria-label="Attach an image"><Paperclip size={16} /></button>
                  <button type="button" className="tool-button" onClick={() => setShowCamera(true)} title="Take a photo with your camera" aria-label="Take a photo with your camera"><Camera size={16} /></button>
                  <button
                    type="button"
                    className={`tool-button ${voiceListening ? "listening" : ""}`}
                    onClick={toggleListening}
                    disabled={!speechSupported}
                    aria-pressed={voiceListening}
                    aria-label={voiceListening ? "Stop listening" : "Talk instead of typing"}
                    title={speechSupported ? (voiceListening ? "Stop listening" : "Talk — your speech becomes the message") : "Speech recognition is not available in this browser (Chrome and Edge support it)"}
                  >
                    {voiceListening ? <MicOff size={16} /> : <Mic size={16} />}
                  </button>
                  {onDeviceChat && localRuntime?.models.length ? (
                    <label className="model-picker">
                      <Cpu size={15} />
                      <select
                        value={selectedModel ?? ""}
                        onChange={(event) => setSelectedModel(event.target.value)}
                        aria-label="Local model"
                      >
                        {localRuntime.models.map((model) => (
                          <option key={model.name} value={model.name}>
                            {model.name}
                          </option>
                        ))}
                      </select>
                      <ChevronDown size={13} />
                    </label>
                  ) : (
                    <span className="tool-button mode-button mode-label" title="Where this chat runs">
                      {onDeviceChat ? <Cpu size={15} /> : <Sparkles size={15} />}
                      <span>{onDeviceChat ? `On-device · ${localModelLabel}` : goose?.mode === "remote" ? "Remote agent" : "Local Goose"}</span>
                    </span>
                  )}
                </div>
                <div className="composer-right">
                  {speechSupported && (
                    <button
                      type="button"
                      className={`tool-button voice-toggle ${handsFree ? "active" : ""}`}
                      aria-pressed={handsFree}
                      title="Hands-free: send what you say after a pause, then listen again for your reply"
                      onClick={toggleHandsFree}
                    >
                      <AudioLines size={15} />
                      <span>{handsFree ? "Hands-free on" : "Hands-free"}</span>
                    </button>
                  )}
                  <button
                    type="button"
                    className={`tool-button voice-toggle ${autoSpeak ? "active" : ""}`}
                    aria-pressed={autoSpeak}
                    title={autoSpeak ? "Mute spoken replies" : "Speak replies aloud with the built-in voice"}
                    onClick={() => setAutoSpeak((value) => !value)}
                  >
                    {autoSpeak ? <Volume2 size={15} /> : <VolumeX size={15} />}
                    <span>{autoSpeak ? "Voice on" : "Voice off"}</span>
                  </button>
                  {stoppedAt && !streaming && <span className="stopped-label">Stopped</span>}
                  <span className="send-hint">Enter to send · Shift + Enter for new line</span>
                  <button
                    className="send-button"
                    onClick={() => void (streaming ? stop() : send())}
                    disabled={!streaming && ((!draft.trim() && attachedImages.length === 0) || Boolean(permissionRequest))}
                    aria-label={streaming ? "Stop response" : "Send message"}
                  >
                    {streaming ? <Square size={13} fill="currentColor" /> : <ArrowUp size={18} />}
                  </button>
                </div>
              </div>
            </div>
            <div className="composer-footnote">
              <ShieldCheck size={12} />
              <span>
                {providerChatSelected
                  ? `This chat uses your configured model provider. The API key stays on the Miyori server and is never sent to the browser.${activeCompanion ? ` Active companion: ${activeCompanion.name}.` : ""}`
                  : onDeviceChat
                    ? `This chat runs on your Mac with ${localModelLabel}. Nothing leaves the device. ${activeCompanion ? `${activeCompanion.name}'s personality shapes the replies.` : "Choose a companion to shape the replies."}`
                    : `${goose?.mode === "remote" ? "This workspace lives on the remote agent server. Agent tools run there under that server's security policy, not inside a sandbox created by Miyori." : "The selected folder sets the local Goose working directory. It is not an OS sandbox. Goose tools inherit the access granted to the Goose process."}${activeCompanion ? ` Active companion: ${activeCompanion.name}. Its profile context is included with each message sent to the ${goose?.mode === "remote" ? "remote server" : "local Goose runtime"}.` : " Choose a companion to personalize your chat."}`}
              </span>
            </div>
          </div>
        </div>

        <footer className="statusbar"><div><span className={`status-dot ${gooseReady || localRuntime?.available ? "online" : goose ? "offline" : ""}`} />{gooseReady ? (goose?.mode === "remote" ? "Remote agent connected" : "Local Goose connected") : localRuntime?.available ? `On-device companion · ${localModelLabel}` : "Companion resting"}<span className="status-divider">·</span>{runningSessionId ? "Talking…" : "Here with you"}</div><div><AudioLines size={13} /> {autoSpeak ? "Voice replies on" : "Built-in free voice"} <span className="status-divider">·</span><button type="button" className="statusbar-button" onClick={() => setShowHelp(true)}><Command size={12} /> Shortcuts</button></div></footer>
      </main>

      {showCompanionLibrary && (
        <CompanionLibrary
          onClose={() => {
            setShowCompanionLibrary(false);
            void refreshActiveCompanion();
          }}
          onUse={(profile) => void useCompanion(profile)}
          activeProfileId={activeCompanion?.id ?? null}
        />
      )}
      {showVrmStudio && (
        <VrmStudio
          background={stageBackground}
          onClose={() => {
            setShowVrmStudio(false);
            void refreshActiveCompanion();
          }}
          onCompanionUpdated={() => void refreshActiveCompanion()}
        />
      )}
      {showStudio && (
        <StudioPanel
          initialTab={showStudio}
          onClose={() => setShowStudio(null)}
          onUseAgent={(agent) => {
            setSelectedAgentId(agent?.id ?? null);
            setNotice(agent ? `${agent.name} is shaping this conversation.` : "Agent instructions cleared.");
          }}
          activeAgentId={selectedAgentId}
        />
      )}
      {showAgentSettings && (
        <AgentSettingsModal
          onClose={() => setShowAgentSettings(false)}
          onSaved={() => void refreshGoose()}
          onStartProviderChat={(connectionId) => void createProviderSession(connectionId)}
        />
      )}

      {showCamera && (
        <div className="modal-backdrop">
          <div className="permission-dialog camera-dialog" role="dialog" aria-modal="true" aria-labelledby="camera-title">
            <div className="permission-header">
              <div className="permission-badge"><Camera size={18} /></div>
              <div>
                <div className="permission-eyebrow">CAMERA</div>
                <h2 id="camera-title">Take a photo to attach</h2>
              </div>
            </div>
            <p className="permission-detail">The camera runs only while this dialog is open. Nothing is recorded or sent until you capture a photo and send your message.</p>
            <video ref={videoRef} className="camera-video" autoPlay playsInline muted />
            <div className="token-actions">
              <button type="button" className="permission-secondary" onClick={() => setShowCamera(false)}>Cancel</button>
              <button type="button" className="permission-option primary" onClick={captureFromCamera}>Capture photo</button>
            </div>
          </div>
        </div>
      )}

      {showHelp && (
        <div className="modal-backdrop">
          <div className="permission-dialog" role="dialog" aria-modal="true" aria-labelledby="help-title">
            <div className="permission-header">
              <div className="permission-badge"><CircleHelp size={18} /></div>
              <div>
                <div className="permission-eyebrow">HELP</div>
                <h2 id="help-title">Talking with Miyori</h2>
              </div>
            </div>
            <div className="permission-detail help-list">
              <p><strong>Enter</strong> sends · <strong>Shift + Enter</strong> adds a new line.</p>
              <p><strong>⌘K / Ctrl + K</strong> jumps to the message box from anywhere.</p>
              <p>The paperclip attaches up to 4 images; the camera button takes a photo. Images go to the current model only when you send — pick a vision-capable model for photo questions. On-device chat uses models that accept images, if installed.</p>
              <p>Spoken replies use your browser&apos;s built-in voice for free (each companion can name a preferred voice). An optional ElevenLabs key in Settings enables neural speech for the test-voice button.</p>
              <p>The microphone button turns speech into the message box (Chrome and Edge). Hands-free sends after you pause and listens again after each reply; talking while Miyori speaks stops the voice first. Audio goes to your browser&apos;s speech service, never to the Miyori server.</p>
              <p>Hide the companion with the box icon in the top bar when you want a plain chat.</p>
            </div>
            <div className="token-actions">
              <button type="button" className="permission-option primary" onClick={() => setShowHelp(false)}>Done</button>
            </div>
          </div>
        </div>
      )}

      {showTokenPrompt && isBrowser && (
        <div className="modal-backdrop">
          <form
            className="permission-dialog token-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="token-title"
            onSubmit={(event) => {
              event.preventDefault();
              setServerToken(tokenDraft.trim());
              window.location.reload();
            }}
          >
            <div className="permission-header">
              <div className="permission-badge"><KeyRound size={18} /></div>
              <div>
                <div className="permission-eyebrow">SERVER TOKEN REQUIRED</div>
                <h2 id="token-title">This Miyori server is protected</h2>
              </div>
            </div>
            <p className="permission-detail">
              The server was started with <code>MIYORI_SERVER_TOKEN</code>. Paste the same
              token to continue. It is kept only in this browser tab&apos;s session storage
              and sent to this server — never stored in the database.
            </p>
            <input
              className="token-input"
              type="password"
              autoComplete="off"
              autoFocus
              placeholder="Server token"
              value={tokenDraft}
              onChange={(event) => setTokenDraft(event.target.value)}
              aria-label="Server token"
            />
            <div className="token-actions">
              <button
                type="button"
                className="permission-secondary"
                onClick={() => { setShowTokenPrompt(false); setTokenPromptDismissed(true); }}
              >
                Not now
              </button>
              <button type="submit" className="permission-option allow" disabled={!tokenDraft.trim()}>
                Connect
              </button>
            </div>
          </form>
        </div>
      )}

      {permissionRequest && !isBrowser && (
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
