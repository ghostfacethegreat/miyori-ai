import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type ChangeEvent, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  Check,
  Download,
  FileUp,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Upload,
  UserRound,
  X,
} from "lucide-react";

import type { CompanionProfile } from "../lib/types";
import { isVrmAssetPath } from "../lib/vrm";

const LazyVrmViewport = lazy(() => import("./VrmViewport"));

type ProfileInput = {
  name: string;
  tagline: string;
  description: string;
  personality: string;
  tags: string;
  avatarPath: string | null;
  voiceId: string | null;
};

type Draft = Omit<ProfileInput, "avatarPath" | "voiceId"> & {
  avatarPath: string;
  voiceId: string;
};

const emptyDraft = (): Draft => ({
  name: "",
  tagline: "",
  description: "",
  personality: "",
  tags: "",
  avatarPath: "",
  voiceId: "",
});

function asString(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function toProfileInput(value: Draft): ProfileInput {
  return {
    name: value.name.trim(),
    tagline: value.tagline.trim(),
    description: value.description.trim(),
    personality: value.personality.trim(),
    tags: value.tags.trim(),
    avatarPath: value.avatarPath.trim() || null,
    voiceId: value.voiceId.trim() || null,
  };
}

function toDraft(profile: CompanionProfile): Draft {
  return {
    name: profile.name,
    tagline: profile.tagline,
    description: profile.description,
    personality: profile.personality,
    tags: profile.tags,
    avatarPath: profile.avatarPath ?? "",
    voiceId: profile.voiceId ?? "",
  };
}

function safeFilename(value: string): string {
  return value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "") || "companion";
}

export default function CompanionLibrary({
  onClose,
  onUse,
  activeProfileId,
}: {
  onClose: () => void;
  onUse: (profile: CompanionProfile | null) => void;
  activeProfileId: string | null;
}) {
  const [profiles, setProfiles] = useState<CompanionProfile[]>([]);
  const [draft, setDraft] = useState<Draft>(emptyDraft);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [importingAvatar, setImportingAvatar] = useState(false);
  const [avatarPreviewPath, setAvatarPreviewPath] = useState<string | null>(null);
  const importRef = useRef<HTMLInputElement>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const result = await invoke<CompanionProfile[]>("list_companion_profiles");
      setProfiles(Array.isArray(result) ? result : []);
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const visibleProfiles = useMemo(() => {
    const query = search.trim().toLowerCase();
    if (!query) return profiles;
    return profiles.filter((profile) =>
      [profile.name, profile.tagline, profile.description, profile.personality, profile.tags]
        .join(" ")
        .toLowerCase()
        .includes(query),
    );
  }, [profiles, search]);

  const startNew = () => {
    setEditingId(null);
    setDraft(emptyDraft());
    setAvatarPreviewPath(null);
    setError(null);
  };

  const editProfile = (profile: CompanionProfile) => {
    setEditingId(profile.id);
    setDraft(toDraft(profile));
    setAvatarPreviewPath(isVrmAssetPath(profile.avatarPath) ? profile.avatarPath : null);
    setError(null);
  };

  const saveProfile = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError(null);

    try {
      const profile = toProfileInput(draft);
      if (editingId) {
        await invoke("update_companion_profile", {
          profileId: editingId,
          profile,
        });
      } else {
        await invoke("create_companion_profile", { profile });
      }
      await refresh();
      startNew();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  };

  const deleteProfile = async (profile: CompanionProfile) => {
    const confirmed = window.confirm(
      `Delete “${profile.name}” from this device? This cannot be undone.`,
    );
    if (!confirmed) return;

    try {
      await invoke("delete_companion_profile", { profileId: profile.id });
      if (editingId === profile.id) startNew();
      await refresh();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  const exportProfile = (profile: CompanionProfile) => {
    const payload = {
      schemaVersion: 1,
      kind: "miyori-companion-profile",
      exportedAt: new Date().toISOString(),
      profile: {
        name: profile.name,
        tagline: profile.tagline,
        description: profile.description,
        personality: profile.personality,
        tags: profile.tags,
        avatarPath: profile.avatarPath,
        voiceId: profile.voiceId,
      },
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], {
      type: "application/json",
    });
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url;
    link.download = `${safeFilename(profile.name)}.miyori-profile.json`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
  };

  const importProfile = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;

    try {
      const parsed: unknown = JSON.parse(await file.text());
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        throw new Error("The file must contain one companion profile JSON object.");
      }
      const root = parsed as Record<string, unknown>;
      if (root.kind !== "miyori-companion-profile" || root.schemaVersion !== 1) {
        throw new Error("Unsupported companion profile format. Import a Miyori profile exported with schema version 1.");
      }
      if (!root.profile || typeof root.profile !== "object" || Array.isArray(root.profile)) {
        throw new Error("The companion profile file is missing its profile object.");
      }
      const source = root.profile as Record<string, unknown>;
      const profile: ProfileInput = {
        name: asString(source.name).trim(),
        tagline: asString(source.tagline),
        description: asString(source.description),
        personality: asString(source.personality),
        tags: asString(source.tags),
        avatarPath: asString(source.avatarPath).trim() || null,
        voiceId: asString(source.voiceId).trim() || null,
      };
      if (!profile.name) throw new Error("The imported profile needs a name.");
      await invoke("create_companion_profile", { profile });
      await refresh();
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  };

  const importAvatar = async () => {
    const selected = await open({
      multiple: false,
      directory: false,
      title: "Import a VRM avatar for this companion",
      filters: [{ name: "VRM avatar", extensions: ["vrm"] }],
    });
    if (typeof selected !== "string") return;

    setImportingAvatar(true);
    setError(null);
    try {
      const path = await invoke<string>("import_vrm_avatar", { filePath: selected });
      setDraft((current) => ({ ...current, avatarPath: path }));
      setAvatarPreviewPath(path);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setImportingAvatar(false);
    }
  };

  const avatarPathInvalid = Boolean(draft.avatarPath.trim()) && !isVrmAssetPath(draft.avatarPath);

  return (
    <div className="companion-library-backdrop">
      <section
        className="companion-library"
        role="dialog"
        aria-modal="true"
        aria-labelledby="companion-library-title"
      >
        <header className="companion-library-header">
          <div className="companion-library-title">
            <div className="companion-library-mark"><Sparkles size={18} /></div>
            <div>
              <span className="companion-library-kicker">MIYORI / LOCAL LIBRARY</span>
              <h2 id="companion-library-title">Companion profiles</h2>
            </div>
          </div>
          <button className="icon-button" onClick={onClose} aria-label="Close companion library">
            <X size={18} />
          </button>
        </header>

        <div className="companion-library-toolbar">
          <label className="companion-search">
            <Search size={15} />
            <input
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              placeholder="Search profiles"
              aria-label="Search companion profiles"
            />
          </label>
          <div className="companion-toolbar-actions">
            <input
              ref={importRef}
              type="file"
              accept="application/json,.json"
              className="visually-hidden"
              onChange={(event) => void importProfile(event)}
            />
            <button className="companion-secondary-button" onClick={() => importRef.current?.click()}>
              <Upload size={14} /> Import
            </button>
            {activeProfileId && (
              <button className="companion-secondary-button" onClick={() => onUse(null)}>
                Clear active companion
              </button>
            )}
            <button className="companion-primary-button" onClick={startNew}>
              <Plus size={15} /> New profile
            </button>
          </div>
        </div>

        {error && <div className="companion-error" role="alert">{error}</div>}

        <div className="companion-library-body">
          <aside className="companion-list" aria-label="Saved companion profiles">
            <div className="companion-list-heading">
              <span>YOUR PROFILES</span>
              <span>{profiles.length.toString().padStart(2, "0")}</span>
            </div>
            {loading ? (
              <div className="companion-empty">Loading local profiles…</div>
            ) : visibleProfiles.length === 0 ? (
              <div className="companion-empty">
                {profiles.length ? "No profiles match this search." : "No profiles yet. Create one to define a companion identity."}
              </div>
            ) : (
              visibleProfiles.map((profile) => (
                <article
                  className={`companion-profile-card ${editingId === profile.id ? "selected" : ""}`}
                  key={profile.id}
                >
                  <button className="companion-profile-main" onClick={() => editProfile(profile)}>
                    <span className="companion-profile-avatar">
                      {profile.name.slice(0, 1).toUpperCase() || <UserRound size={17} />}
                    </span>
                    <span className="companion-profile-copy">
                      <strong>{profile.name}</strong>
                      <small>{profile.tagline || "No tagline"}</small>
                      <small className="companion-profile-tags">{profile.tags || "No tags"}</small>
                    </span>
                  </button>
                  <div className="companion-profile-actions">
                    <button
                      className="companion-secondary-button companion-use-button"
                      onClick={() => onUse(profile)}
                      disabled={activeProfileId === profile.id}
                      aria-label={activeProfileId === profile.id ? `${profile.name} is active` : `Use ${profile.name} in chat`}
                    >
                      {activeProfileId === profile.id ? <Check size={13} /> : <Sparkles size={13} />}
                      {activeProfileId === profile.id ? "Active" : "Use in chat"}
                    </button>
                    <button
                      className="icon-button tiny"
                      onClick={() => exportProfile(profile)}
                      aria-label={`Export ${profile.name}`}
                      title="Export JSON"
                    >
                      <Download size={13} />
                    </button>
                    <button
                      className="icon-button tiny danger-icon"
                      onClick={() => void deleteProfile(profile)}
                      aria-label={`Delete ${profile.name}`}
                      title="Delete profile"
                    >
                      <Trash2 size={13} />
                    </button>
                  </div>
                </article>
              ))
            )}
          </aside>

          <form className="companion-editor" onSubmit={(event) => void saveProfile(event)}>
            <div className="companion-editor-heading">
              <div>
                <span className="companion-library-kicker">IDENTITY</span>
                <h3>{editingId ? "Edit profile" : "Create a companion"}</h3>
              </div>
              {editingId && <span className="companion-id">{editingId.slice(0, 18)}</span>}
            </div>

            <div className="companion-form-grid">
              <label className="companion-field">
                <span>Name <b>*</b></span>
                <input
                  value={draft.name}
                  onChange={(event) => setDraft((current) => ({ ...current, name: event.target.value }))}
                  maxLength={48}
                  required
                  placeholder="Miyori"
                />
              </label>
              <label className="companion-field">
                <span>Tagline</span>
                <input
                  value={draft.tagline}
                  onChange={(event) => setDraft((current) => ({ ...current, tagline: event.target.value }))}
                  maxLength={120}
                  placeholder="A quiet mind for complex work"
                />
              </label>
              <label className="companion-field companion-field-wide">
                <span>Description</span>
                <textarea
                  value={draft.description}
                  onChange={(event) => setDraft((current) => ({ ...current, description: event.target.value }))}
                  maxLength={1200}
                  rows={3}
                  placeholder="What is this companion for?"
                />
              </label>
              <label className="companion-field companion-field-wide">
                <span>Personality notes</span>
                <textarea
                  value={draft.personality}
                  onChange={(event) => setDraft((current) => ({ ...current, personality: event.target.value }))}
                  maxLength={2000}
                  rows={4}
                  placeholder="Tone, temperament, communication style, boundaries…"
                />
              </label>
              <label className="companion-field companion-field-wide">
                <span>Tags <small>comma separated</small></span>
                <input
                  value={draft.tags}
                  onChange={(event) => setDraft((current) => ({ ...current, tags: event.target.value }))}
                  maxLength={300}
                  placeholder="coding, concise, creative"
                />
              </label>
              <div className="companion-field companion-field-wide companion-avatar-field">
                <span>VRM avatar <small>optional · local import is free</small></span>
                <div className="companion-avatar-row">
                  <input
                    value={draft.avatarPath}
                    onChange={(event) => setDraft((current) => ({ ...current, avatarPath: event.target.value }))}
                    onBlur={(event) => {
                      const path = event.target.value.trim();
                      setAvatarPreviewPath(isVrmAssetPath(path) ? path : null);
                    }}
                    maxLength={1024}
                    placeholder="/path/to/avatar.vrm"
                    aria-label="VRM avatar file path"
                  />
                  <button
                    type="button"
                    className="companion-secondary-button"
                    onClick={() => void importAvatar()}
                    disabled={importingAvatar}
                  >
                    <FileUp size={14} /> {importingAvatar ? "Importing…" : "Import VRM"}
                  </button>
                  {draft.avatarPath && (
                    <button
                      type="button"
                      className="companion-secondary-button"
                      onClick={() => {
                        setDraft((current) => ({ ...current, avatarPath: "" }));
                        setAvatarPreviewPath(null);
                      }}
                    >
                      Clear
                    </button>
                  )}
                </div>
                <small className="companion-field-hint">
                  Imports are copied into Miyori's avatar folder and loaded through Tauri's asset protocol. Saving this
                  profile persists the assignment across restarts.
                </small>
                {avatarPathInvalid && (
                  <small className="companion-field-warning">Choose a .vrm file. Other file types are not rendered.</small>
                )}
                {avatarPreviewPath && (
                  <div className="companion-avatar-preview">
                    <Suspense fallback={<div className="vrm-viewport-skeleton">Preparing avatar preview…</div>}>
                      <LazyVrmViewport avatarPath={avatarPreviewPath} expression="neutral" />
                    </Suspense>
                  </div>
                )}
              </div>
              <label className="companion-field">
                <span>Voice ID <small>optional</small></span>
                <input
                  value={draft.voiceId}
                  onChange={(event) => setDraft((current) => ({ ...current, voiceId: event.target.value }))}
                  maxLength={128}
                  placeholder="provider voice identifier"
                />
              </label>
            </div>

            <div className="companion-editor-footer">
              <p>Profiles stay in local storage. The selected companion's identity and personality notes are included with each message sent to your remote agent, or to local Goose when you choose local mode.</p>
              <div>
                <button type="button" className="companion-secondary-button" onClick={startNew}>
                  Clear
                </button>
                <button type="submit" className="companion-primary-button" disabled={saving || !draft.name.trim()}>
                  {saving ? "Saving…" : editingId ? "Save changes" : "Create profile"}
                </button>
              </div>
            </div>
          </form>
        </div>
      </section>
    </div>
  );
}
