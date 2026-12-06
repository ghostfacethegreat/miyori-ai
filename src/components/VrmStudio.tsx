import { lazy, Suspense, useEffect, useState, type FormEvent } from "react";
import {
  convertFileSrc,
  invoke,
  isBrowser,
  pickAvatarFile,
  pickFile,
  uploadAvatarFile,
} from "../lib/bridge";
import { Box, Check, CircleAlert, CloudUpload, Copy, Download, FileImage, FileUp, KeyRound, LoaderCircle, RefreshCw, Sparkles, UserRound, X } from "lucide-react";
import type { CompanionProfile } from "../lib/types";
import { VRM_EXPRESSION_OPTIONS, type VrmExpressionPreset } from "../lib/vrm";

const LazyVrmViewport = lazy(() => import("./VrmViewport"));

type VrmSettings = {
  provider: string;
  hasApiKey: boolean;
  apiTokens: number | null;
  imageCostTokens: number;
  lastJobId: string | null;
};

const DEFAULT_VRM_SETTINGS: VrmSettings = {
  provider: "riggle",
  hasApiKey: false,
  apiTokens: null,
  imageCostTokens: 25,
  lastJobId: null,
};

/** The server may send only `hasKey`; the studio reads every field blindly. */
function normalizeVrmSettings(
  result: Partial<VrmSettings> & { hasKey?: boolean },
): VrmSettings {
  return {
    ...DEFAULT_VRM_SETTINGS,
    ...result,
    hasApiKey: result.hasApiKey ?? result.hasKey ?? false,
    apiTokens: result.apiTokens ?? null,
    imageCostTokens: result.imageCostTokens ?? DEFAULT_VRM_SETTINGS.imageCostTokens,
    lastJobId: result.lastJobId ?? null,
  };
}

type VrmGenerationStatus = {
  jobId: string;
  status: string;
  stage: string | null;
  avatarPath: string | null;
  previewPath: string | null;
  error: string | null;
  refunded: boolean;
};

export default function VrmStudio({
  onClose,
  onCompanionUpdated,
  background,
}: {
  onClose: () => void;
  onCompanionUpdated?: () => void;
  /** Stage background id, shared with the chat rail. */
  background?: string;
}) {
  const [settings, setSettings] = useState<VrmSettings>(DEFAULT_VRM_SETTINGS);
  const [apiKey, setApiKey] = useState("");
  const [imagePath, setImagePath] = useState("");
  const [loading, setLoading] = useState(true);
  const [savingKey, setSavingKey] = useState(false);
  const [starting, setStarting] = useState(false);
  const [importing, setImporting] = useState(false);
  const [importedAvatarPath, setImportedAvatarPath] = useState<string | null>(null);
  const [previewAvatarPath, setPreviewAvatarPath] = useState<string | null>(null);
  const [previewExpression, setPreviewExpression] = useState<VrmExpressionPreset>("neutral");
  const [profiles, setProfiles] = useState<CompanionProfile[]>([]);
  const [selectedProfileId, setSelectedProfileId] = useState("");
  const [assigning, setAssigning] = useState(false);
  const [jobId, setJobId] = useState<string | null>(null);
  const [job, setJob] = useState<VrmGenerationStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copyDone, setCopyDone] = useState(false);

  const refreshProfiles = async () => {
    try {
      const list = await invoke<CompanionProfile[]>("list_companion_profiles");
      const safeList = Array.isArray(list) ? list : [];
      setProfiles(safeList);
      setSelectedProfileId((current) =>
        current && safeList.some((profile) => profile.id === current)
          ? current
          : safeList[0]?.id ?? "",
      );
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  const isJobActive = (status: string) =>
    ["queued", "pending", "processing", "running"].includes(status.toLowerCase());
  const isJobComplete = (status: string) =>
    ["succeeded", "failed", "cancelled", "canceled"].includes(status.toLowerCase());

  const refreshSettings = async () => {
    try {
      const result = await invoke<VrmSettings>("get_vrm_settings");
      setSettings(normalizeVrmSettings(result));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  useEffect(() => {
    let active = true;
    void refreshProfiles();
    void invoke<VrmSettings>("get_vrm_settings")
      .then((result) => {
        if (active) setSettings(normalizeVrmSettings(result));
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : String(reason));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!jobId || (job && !isJobActive(job.status))) return;
    let cancelled = false;
    let timer: number | undefined;

    const poll = async () => {
      try {
        const result = await invoke<VrmGenerationStatus>("get_vrm_generation_status", { jobId });
        if (cancelled) return;
        setJob(result);
        if (result.status === "succeeded") {
          if (result.avatarPath) setPreviewAvatarPath(result.avatarPath);
          setNotice("Your VRM is ready. The model was saved to Miyori's avatar folder; an expression preview is included when the provider supplies one.");
          await refreshSettings();
        } else if (isJobComplete(result.status)) {
          setError(result.error || (result.status === "failed" ? "The VRM conversion failed." : "The VRM job ended before a model was returned."));
          setNotice(result.refunded ? "Riggle reports that the API tokens were refunded." : null);
        } else {
          timer = window.setTimeout(poll, 4500);
        }
      } catch (reason) {
        if (cancelled) return;
        setError(reason instanceof Error ? reason.message : String(reason));
        timer = window.setTimeout(poll, 8000);
      }
    };

    timer = window.setTimeout(poll, 1000);
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [jobId, job?.status]);

  const saveKey = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (savingKey || !apiKey.trim()) return;
    setSavingKey(true);
    setError(null);
    setNotice(null);
    try {
      await invoke("save_vrm_settings", { apiKey });
      setApiKey("");
      await refreshSettings();
      setNotice("Riggle API key saved in the OS credential store.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSavingKey(false);
    }
  };

  const importExistingVrm = async () => {
    const file = await pickAvatarFile();
    if (!file) return;

    setImporting(true);
    setError(null);
    setNotice(null);
    try {
      const path = await uploadAvatarFile(file);
      setImportedAvatarPath(path);
      setPreviewAvatarPath(path);
      setPreviewExpression("neutral");
      await refreshProfiles();
      setNotice("VRM imported and copied into Miyori. This local import is free and uses no API credits. Assign it to a companion below.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setImporting(false);
    }
  };

  const chooseImage = async () => {
    const file = await pickFile("image/png,image/jpeg");
    if (!file) return;
    // A browser cannot hand a native file path to the server-side generator.
    // Keep the reference for preview, but generation stays a desktop feature.
    setImagePath(URL.createObjectURL(file));
    setError(
      "Image-to-VRM generation needs the desktop shell. Import an existing .vrm avatar here for free.",
    );
  };

  const startGeneration = async () => {
    if (!settings.hasApiKey) {
      setError("Add your Riggle API key before generating a model.");
      return;
    }
    if (!imagePath) {
      setError("Choose a full-body PNG or JPG character image first.");
      return;
    }
    const approved = window.confirm(
      "Generate a VRM from this image for 25 Riggle API tokens? This is a paid provider operation. Miyori will not buy tokens or charge your card. Continue?"
    );
    if (!approved) return;

    setStarting(true);
    setError(null);
    setNotice(null);
    setJob(null);
    try {
      const result = await invoke<{ jobId: string; status: string; stage: string | null; costTokens: number }>(
        "start_vrm_generation",
        { imagePath },
      );
      setJobId(result.jobId);
      setJob({
        jobId: result.jobId,
        status: result.status,
        stage: result.stage,
        avatarPath: null,
        previewPath: null,
        error: null,
        refunded: false,
      });
      setNotice("Generation started. Keep Avatar Studio open to watch the job.");
      await refreshSettings();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setStarting(false);
    }
  };

  const resumeLastJob = () => {
    if (!settings.lastJobId) return;
    setError(null);
    setNotice("Checking the latest Riggle generation job…");
    setJobId(settings.lastJobId);
    setJob({
      jobId: settings.lastJobId,
      status: "processing",
      stage: "checking",
      avatarPath: null,
      previewPath: null,
      error: null,
      refunded: false,
    });
  };

  const copyPath = async () => {
    if (!job?.avatarPath) return;
    try {
      await navigator.clipboard.writeText(job.avatarPath);
      setCopyDone(true);
      window.setTimeout(() => setCopyDone(false), 1800);
    } catch {
      setError("Could not copy the file path. Select and copy it manually.");
    }
  };

  const assignAvatar = async () => {
    if (!previewAvatarPath || !selectedProfileId || assigning) return;
    setAssigning(true);
    setError(null);
    setNotice(null);
    try {
      const updated = await invoke<CompanionProfile>("assign_companion_avatar", {
        profileId: selectedProfileId,
        avatarPath: previewAvatarPath,
      });
      setProfiles((current) =>
        current.map((profile) => (profile.id === updated.id ? updated : profile)),
      );
      setNotice(
        `${updated.name} now uses this avatar. The assignment is saved and will be restored when Miyori restarts.`,
      );
      onCompanionUpdated?.();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setAssigning(false);
    }
  };

  const imageName = imagePath.split(/[\\/]/).pop() || "No image selected";
  const jobInProgress = Boolean(job && isJobActive(job.status));

  return (
    <div className="vrm-studio-backdrop">
      <section className="vrm-studio" role="dialog" aria-modal="true" aria-labelledby="vrm-studio-title">
        <header className="vrm-studio-header">
          <div className="vrm-studio-title-wrap">
            <div className="vrm-studio-icon"><Box size={19} /></div>
            <div>
              <span className="agent-settings-kicker">MIYORI / CHARACTER CREATION</span>
              <h2 id="vrm-studio-title">VRM Studio</h2>
              <p>Import a VRM for free, or optionally generate one through a paid provider.</p>
            </div>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close VRM Studio"><X size={18} /></button>
        </header>

        {error && <div className="companion-error vrm-studio-message" role="alert"><CircleAlert size={14} />{error}</div>}
        {notice && <div className="agent-settings-notice vrm-studio-message" role="status">{notice}</div>}

        <div className="vrm-studio-content">
          {previewAvatarPath && (
            <section className="vrm-generator-card vrm-preview-card">
              <div className="vrm-section-heading">
                <div><span className="vrm-step">LIVE</span><h3>Interactive avatar preview</h3></div>
                <span className="vrm-format-tag">VRM 0.X · VRM 1.0</span>
              </div>
              <div className="vrm-preview-layout">
                <div className="vrm-live-stage">
                  <Suspense fallback={<div className="vrm-viewport-skeleton">Preparing preview…</div>}>
                    <LazyVrmViewport avatarPath={previewAvatarPath} expression={previewExpression} background={background} />
                  </Suspense>
                </div>
                <div className="vrm-assign-panel">
                  <div className="vrm-assign-heading">
                    <UserRound size={15} />
                    <div>
                      <strong>Assign to a companion</strong>
                      <small>The path is stored in the companion profile and restored on launch.</small>
                    </div>
                  </div>
                  {profiles.length === 0 ? (
                    <p className="vrm-provider-note">
                      Create a companion profile in the Companion Library first, then return here to assign this avatar.
                    </p>
                  ) : (
                    <>
                      <label className="vrm-assign-field">
                        <span>Companion profile</span>
                        <select
                          value={selectedProfileId}
                          onChange={(event) => setSelectedProfileId(event.target.value)}
                        >
                          {profiles.map((profile) => (
                            <option key={profile.id} value={profile.id}>
                              {profile.name}
                              {profile.avatarPath ? " · avatar set" : ""}
                            </option>
                          ))}
                        </select>
                      </label>
                      <button
                        type="button"
                        className="vrm-generate-button vrm-assign-button"
                        onClick={() => void assignAvatar()}
                        disabled={assigning || !selectedProfileId}
                      >
                        {assigning ? <LoaderCircle size={15} className="vrm-spin" /> : <Check size={15} />}
                        {assigning ? "Saving assignment…" : "Assign avatar"}
                      </button>
                    </>
                  )}
                  <div className="vrm-preview-expression">
                    <span>EXPRESSION</span>
                    <div role="group" aria-label="Preview expression">
                      {VRM_EXPRESSION_OPTIONS.map((option) => (
                        <button
                          key={option.id}
                          type="button"
                          className={previewExpression === option.id ? "active" : ""}
                          aria-pressed={previewExpression === option.id}
                          onClick={() => setPreviewExpression(option.id)}
                        >
                          {option.label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <a
                    className="companion-secondary-button vrm-download-button"
                    href={convertFileSrc(previewAvatarPath)}
                    download={previewAvatarPath.split(/[\\/]/).filter(Boolean).pop() ?? "avatar.vrm"}
                  >
                    <Download size={14} /> Download .vrm
                  </a>
                  <p className="vrm-provider-note">
                    {isBrowser
                      ? "Avatar files are served by your Miyori server from its avatar folder and are never uploaded anywhere. "
                      : "Local VRM files load through Tauri's asset protocol and are never uploaded. "}
                    Chat speech motion is procedural while Miyori's voice plays; it is not audio-synced lip movement.
                  </p>
                </div>
              </div>
            </section>
          )}
          <section className="vrm-generator-card">
            <div className="vrm-section-heading">
              <div><span className="vrm-step">00</span><h3>Use an existing avatar · Free</h3></div>
              <span className="vrm-provider-state connected">NO API KEY</span>
            </div>
            <p className="vrm-provider-note">Already have a VRM from VRoid Studio or another creator? Import it directly. Miyori copies it to your local avatar library without uploading it or using provider credits.</p>
            <button className="companion-secondary-button" type="button" onClick={() => void importExistingVrm()} disabled={importing}>
              <FileUp size={14} /> {importing ? "Importing…" : "Import a VRM file"}
            </button>
            {importedAvatarPath && (
              <label className="vrm-path-field"><span>Imported avatar path</span><input readOnly value={importedAvatarPath} /></label>
            )}
          </section>
          {isBrowser && (
            <section className="vrm-generator-card">
              <div className="vrm-section-heading">
                <div><span className="vrm-step">—</span><h3>Create a model from an image</h3></div>
                <span className="vrm-format-tag">DESKTOP BUILD</span>
              </div>
              <p className="vrm-provider-note">
                Image-to-VRM generation with your own Riggle key runs in Miyori's desktop build; the browser
                build does not pretend otherwise. Here, import is free: export a model from VRoid Studio (or use
                any VRM you own), then preview it, try expressions and stage backgrounds, assign it to a
                companion, or download the file again. Nothing leaves this Miyori server.
              </p>
            </section>
          )}
          {!isBrowser && (
            <>
          <section className="vrm-generator-card">
            <div className="vrm-section-heading">
              <div><span className="vrm-step">01</span><h3>Connect the generator</h3></div>
              <span className={settings.hasApiKey ? "vrm-provider-state connected" : "vrm-provider-state"}>{settings.hasApiKey ? "KEY SAVED" : "NOT CONNECTED"}</span>
            </div>

            <form className="vrm-key-form" onSubmit={(event) => void saveKey(event)}>
              <label className="agent-settings-field">
                <span>Riggle API key <b>{settings.hasApiKey ? "Saved in OS keyring" : "Required"}</b></span>
                <div className="agent-secret-input">
                  <KeyRound size={15} />
                  <input
                    type="password"
                    value={apiKey}
                    onChange={(event) => setApiKey(event.target.value)}
                    placeholder={settings.hasApiKey ? "Enter a new key to rotate it" : "Paste your Riggle API key"}
                    autoComplete="new-password"
                    required={!settings.hasApiKey}
                  />
                </div>
              </label>
              <button type="submit" className="companion-secondary-button" disabled={savingKey || (!apiKey.trim() && settings.hasApiKey)}>
                <Check size={14} /> {savingKey ? "Saving…" : "Save key"}
              </button>
            </form>

            <div className="vrm-credit-row">
              <div><span>AVAILABLE API TOKENS</span><strong>{loading ? "Checking…" : settings.apiTokens === null ? "Not checked" : settings.apiTokens.toLocaleString()}</strong></div>
              <div><span>IMAGE → VRM</span><strong>{settings.imageCostTokens} tokens / model</strong></div>
              <button className="icon-button tiny" onClick={() => void refreshSettings()} aria-label="Refresh Riggle balance" title="Refresh token balance"><RefreshCw size={13} /></button>
            </div>
            <p className="vrm-provider-note">Riggle API tokens are prepaid separately from any Studio balance. There are no free API tokens. One image costs 25 API tokens, approximately $2.50–$3.75 depending on the pack. Miyori never buys token packs. Generation starts only after your confirmation.</p>
          </section>

          <section className="vrm-generator-card">
            <div className="vrm-section-heading">
              <div><span className="vrm-step">02</span><h3>Choose your character</h3></div>
              <span className="vrm-format-tag">PNG · JPG · 20 MB MAX</span>
            </div>
            <button className="vrm-image-picker" onClick={() => void chooseImage()} type="button">
              <span className="vrm-image-icon"><FileImage size={22} /></span>
              <span><strong>{imageName}</strong><small>{imagePath ? "Reference image selected" : "Select a character image from this Mac"}</small></span>
              <CloudUpload size={17} />
            </button>
            <div className="vrm-image-guidance">
              <strong>For the best result</strong>
              <p>Use one complete humanoid character, standing upright and facing forward, with the full body and arms visible against a simple background. A portrait or headshot cannot create a full humanoid VRM.</p>
            </div>
            <button
              className="vrm-generate-button"
              onClick={() => void startGeneration()}
              disabled={starting || jobInProgress || !imagePath || !settings.hasApiKey}
            >
              {starting ? <LoaderCircle size={16} className="vrm-spin" /> : <Sparkles size={16} />}
              {starting ? "Starting generation…" : "Generate VRM · 25 tokens"}
            </button>
          </section>

          {(job || settings.lastJobId) && (
            <section className="vrm-generator-card vrm-job-card">
              <div className="vrm-section-heading">
                <div><span className="vrm-step">03</span><h3>Generation result</h3></div>
                {jobInProgress && <span className="vrm-provider-state connected"><LoaderCircle size={12} className="vrm-spin" /> PROCESSING</span>}
              </div>
              {job ? (
                <>
                  <div className="vrm-progress-track"><span className={job.status === "succeeded" ? "complete" : job.status === "failed" ? "failed" : ""} /></div>
                  <div className="vrm-stage-row"><span>{job.stage?.replaceAll("_", " ") || job.status}</span><span>{job.status.toUpperCase()}</span></div>
                  {job.avatarPath && (
                    <div className="vrm-result">
                      <div className="vrm-result-file"><Check size={17} /><div><strong>VRM 1.0 model ready</strong><small>Humanoid rig, facial visemes, blink expressions, and look-at support when the input allows it.</small></div></div>
                      {job.previewPath && <video className="vrm-preview-video" src={convertFileSrc(job.previewPath)} controls playsInline />}
                      <label className="vrm-path-field"><span>Saved avatar path</span><input readOnly value={job.avatarPath} /></label>
                      <button className="companion-secondary-button vrm-copy-button" onClick={() => void copyPath()}><Copy size={13} />{copyDone ? "Copied" : "Copy VRM path"}</button>
                    </div>
                  )}
                  {job.status === "failed" && <p className="vrm-failure-note">{job.error || "Conversion failed."} {job.refunded ? "The provider marked the tokens as refunded." : ""}</p>}
                </>
              ) : (
                <button className="companion-secondary-button" onClick={resumeLastJob}>Check last generation job</button>
              )}
            </section>
          )}
            </>
          )}
        </div>

        <footer className="vrm-studio-footer">
          <span>{isBrowser
            ? "Imported files stay in Miyori's avatar folder on this server. Nothing is uploaded."
            : "Generated files are saved locally in Miyori's app data / avatars folder. Your reference image is uploaded to Riggle for conversion."}</span>
          <button className="companion-secondary-button" onClick={onClose}>Done</button>
        </footer>
      </section>
    </div>
  );
}
