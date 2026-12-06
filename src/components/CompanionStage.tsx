import { lazy, Suspense, useState } from "react";
import { Box, EyeOff, Move3D, Sparkles, Upload, Volume2 } from "lucide-react";
import {
  VRM_EXPRESSION_OPTIONS,
  type VrmExpressionPreset,
} from "../lib/vrm";
import type { CompanionProfile } from "../lib/types";
import type { VrmViewportStatus } from "../lib/vrmScene";
import {
  STAGE_BACKGROUNDS,
  resolveStageBackground,
  type StageBackgroundId,
} from "../lib/stageBackgrounds";

const LazyVrmViewport = lazy(() => import("./VrmViewport"));

export default function CompanionStage({
  companion,
  speaking,
  expression,
  background,
  onExpressionChange,
  onBackgroundChange,
  onOpenStudio,
  onHide,
}: {
  companion: CompanionProfile | null;
  speaking: boolean;
  expression: VrmExpressionPreset;
  background: StageBackgroundId;
  onExpressionChange: (preset: VrmExpressionPreset) => void;
  onBackgroundChange: (id: StageBackgroundId) => void;
  onOpenStudio: () => void;
  onHide: () => void;
}) {
  const [status, setStatus] = useState<VrmViewportStatus>({ state: "loading" });
  const avatarPath = companion?.avatarPath;
  const stageBackground = resolveStageBackground(background);

  const statusLabel =
    status.state === "ready"
      ? status.vrmVersion
      : status.state === "loading"
        ? "Loading model"
        : "Model unavailable";

  return (
    <aside className="companion-stage" aria-label="Companion avatar">
      <div className="companion-stage-heading">
        <div className="companion-stage-title">
          <span className="companion-stage-mark">
            <Box size={15} />
          </span>
          <div>
            <span className="companion-stage-kicker">MY COMPANION</span>
            <strong>{companion?.name ?? "Your VTuber"}</strong>
          </div>
        </div>
        <div className="companion-stage-actions">
          <button
            type="button"
            className="icon-button tiny"
            onClick={onOpenStudio}
            aria-label="Open VRM Studio"
            title="Open VRM Studio"
          >
            <Box size={13} />
          </button>
          <button
            type="button"
            className="icon-button tiny"
            onClick={onHide}
            aria-label="Hide companion avatar"
            title="Hide avatar"
          >
            <EyeOff size={13} />
          </button>
        </div>
      </div>

      <div
        className="companion-stage-frame"
        data-stage-background={stageBackground.id}
        style={{ background: stageBackground.css }}
      >
        {avatarPath ? (
          <>
            <Suspense fallback={<div className="vrm-viewport-skeleton">Preparing avatar…</div>}>
              <LazyVrmViewport
                avatarPath={avatarPath}
                speaking={speaking}
                expression={expression}
                background={background}
                onStatus={setStatus}
              />
            </Suspense>
            <div className="companion-stage-badge" data-state={status.state}>
              <span className={`status-dot ${status.state === "ready" ? "online" : status.state === "error" ? "offline" : ""}`} />
              {statusLabel}
            </div>
            {speaking && (
              <div className="companion-stage-speaking" role="status">
                <Volume2 size={12} /> Speaking
              </div>
            )}
          </>
        ) : (
          <div className="companion-empty-state">
            <div className="companion-empty-orb">
              <Sparkles size={22} />
            </div>
            <strong>No VTuber model yet</strong>
            <p>
              Import a <code>.vrm</code> avatar to bring your companion into chat. Local
              imports are free.
            </p>
            <button type="button" className="companion-empty-button" onClick={onOpenStudio}>
              <Upload size={14} /> Import a VRM
            </button>
          </div>
        )}
      </div>

      <div className="companion-scene-panel">
        <div className="companion-expression-label">
          <span>SCENE</span>
          <span className="companion-expression-hint">{stageBackground.label}</span>
        </div>
        <div className="companion-scene-grid" role="group" aria-label="Stage background">
          {STAGE_BACKGROUNDS.map((option) => (
            <button
              key={option.id}
              type="button"
              className={background === option.id ? "active" : ""}
              style={{ backgroundImage: option.swatch }}
              aria-pressed={background === option.id}
              aria-label={option.label}
              title={option.hint}
              onClick={() => onBackgroundChange(option.id)}
            />
          ))}
        </div>
      </div>

      {avatarPath ? (
        <div className="companion-expression-panel">
          <div className="companion-expression-label">
            <span>EXPRESSION</span>
            <span className="companion-expression-hint">
              <Move3D size={10} /> Cursor gaze
            </span>
          </div>
          <div className="companion-expression-grid" role="group" aria-label="Avatar expression">
            {VRM_EXPRESSION_OPTIONS.map((option) => (
              <button
                key={option.id}
                type="button"
                className={expression === option.id ? "active" : ""}
                aria-pressed={expression === option.id}
                onClick={() => onExpressionChange(option.id)}
              >
                {option.label}
              </button>
            ))}
          </div>
        </div>
      ) : (
        <p className="companion-stage-note">
          VRM 0.x and VRM 1.0 avatars are supported. You can assign one to each companion
          profile and it is restored when Miyori restarts.
        </p>
      )}

      {avatarPath && (
        <p className="companion-stage-note">
          Speech motion plays while Miyori's voice is active. It is procedural, not
          audio-synced lip movement. Moving your cursor over the avatar guides its gaze.
        </p>
      )}
    </aside>
  );
}
