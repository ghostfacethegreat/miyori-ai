import { useEffect, useRef, useState, type PointerEvent } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { CircleAlert, LoaderCircle, RefreshCw } from "lucide-react";
import type { VrmExpressionPreset } from "../lib/vrm";
import type { VrmSceneController, VrmViewportStatus } from "../lib/vrmScene";
import { resolveStageBackground } from "../lib/stageBackgrounds";

type VrmViewportProps = {
  avatarPath: string;
  speaking?: boolean;
  expression?: VrmExpressionPreset;
  /** Stage background id. Unknown values fall back to the default. */
  background?: string;
  className?: string;
  onStatus?: (status: VrmViewportStatus) => void;
};

const initialStatus: VrmViewportStatus = { state: "loading" };

function errorText(error: unknown): string {
  if (error instanceof Error && error.message.trim()) return error.message;
  if (typeof error === "string" && error.trim()) return error;
  return "The avatar could not be loaded.";
}

/**
 * Reusable, lazy VRM viewport.
 *
 * The Three.js scene is imported only after this element has been visible, and
 * the render loop is paused whenever the viewport is off-screen or the window
 * is hidden. Chat without an avatar never downloads the renderer chunk.
 */
export default function VrmViewport({
  avatarPath,
  speaking = false,
  expression = "neutral",
  background,
  className,
  onStatus,
}: VrmViewportProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const controllerRef = useRef<VrmSceneController | null>(null);
  const onStatusRef = useRef(onStatus);
  const inViewRef = useRef(false);
  const documentVisibleRef = useRef(true);
  const speakingRef = useRef(speaking);
  const expressionRef = useRef(expression);
  const stageBackground = resolveStageBackground(background);
  const themeRef = useRef(stageBackground.theme);

  const [status, setStatus] = useState<VrmViewportStatus>(initialStatus);
  const [inView, setInView] = useState(false);
  const [documentVisible, setDocumentVisible] = useState(true);
  const [shouldMount, setShouldMount] = useState(false);
  const [retryToken, setRetryToken] = useState(0);

  useEffect(() => {
    onStatusRef.current = onStatus;
  }, [onStatus]);

  useEffect(() => {
    const element = containerRef.current;
    if (!element) return;

    if (typeof IntersectionObserver === "undefined") {
      setInView(true);
      setShouldMount(true);
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries[0];
        const visible = Boolean(entry?.isIntersecting);
        setInView(visible);
        if (visible) setShouldMount(true);
      },
      { threshold: 0.01 },
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const update = () => setDocumentVisible(document.visibilityState !== "hidden");
    update();
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);

  useEffect(() => {
    const active = inView && documentVisible;
    inViewRef.current = inView;
    documentVisibleRef.current = documentVisible;
    controllerRef.current?.setActive(active);
  }, [inView, documentVisible]);

  useEffect(() => {
    if (!shouldMount || !avatarPath) return;
    const container = containerRef.current;
    const canvas = canvasRef.current;
    if (!container || !canvas) return;

    let cancelled = false;
    let controller: VrmSceneController | null = null;
    setStatus({ state: "loading" });

    const publish = (next: VrmViewportStatus) => {
      if (cancelled) return;
      setStatus(next);
      onStatusRef.current?.(next);
    };

    const mount = async () => {
      try {
        const { VrmSceneController: Controller } = await import("../lib/vrmScene");
        if (cancelled) return;

        const reducedMotion =
          typeof window !== "undefined" &&
          typeof window.matchMedia === "function" &&
          window.matchMedia("(prefers-reduced-motion: reduce)").matches;

        controller = await Controller.create({
          canvas,
          onStatus: publish,
          reducedMotion,
          maxPixelRatio: 2,
          theme: themeRef.current,
        });
        if (cancelled) {
          controller.dispose();
          return;
        }

        controllerRef.current = controller;
        const rect = container.getBoundingClientRect();
        controller.resize(rect.width || 1, rect.height || 1);
        controller.setActive(inViewRef.current && documentVisibleRef.current);
        controller.setSpeaking(speakingRef.current);
        controller.setExpression(expressionRef.current);
        await controller.load(convertFileSrc(avatarPath));
      } catch (error) {
        publish({ state: "error", message: errorText(error) });
      }
    };

    void mount();

    return () => {
      cancelled = true;
      controllerRef.current = null;
      controller?.dispose();
    };
    // The controller is recreated only when the file or mount target changes.
    // speaking/expression are pushed through their own effects below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [avatarPath, shouldMount, retryToken]);

  useEffect(() => {
    speakingRef.current = speaking;
    controllerRef.current?.setSpeaking(speaking);
  }, [speaking]);

  useEffect(() => {
    expressionRef.current = expression;
    controllerRef.current?.setExpression(expression);
  }, [expression]);

  useEffect(() => {
    themeRef.current = stageBackground.theme;
    controllerRef.current?.setTheme(stageBackground.theme);
  }, [stageBackground]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      const rect = entry?.contentRect;
      if (rect) controllerRef.current?.resize(rect.width, rect.height);
    });
    observer.observe(container);
    return () => observer.disconnect();
  }, []);

  const handlePointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const container = containerRef.current;
    const controller = controllerRef.current;
    if (!container || !controller) return;
    const rect = container.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    controller.setLookAtPointer(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      ((event.clientY - rect.top) / rect.height) * 2 - 1,
    );
  };

  const handlePointerLeave = () => {
    controllerRef.current?.resetLookAt();
  };

  return (
    <div
      ref={containerRef}
      className={`vrm-viewport ${className ?? ""}`.trim()}
      data-state={status.state}
      data-stage-background={stageBackground.id}
      style={{ background: stageBackground.css }}
      onPointerMove={handlePointerMove}
      onPointerLeave={handlePointerLeave}
    >
      <canvas
        ref={canvasRef}
        className="vrm-canvas"
        role="img"
        aria-label="Interactive 3D companion avatar"
      />
      {status.state !== "ready" && (
        <div className="vrm-viewport-overlay" role="status">
          {status.state === "loading" ? (
            <>
              <LoaderCircle size={16} className="vrm-spin" />
              <span>Loading avatar…</span>
            </>
          ) : (
            <>
              <CircleAlert size={16} />
              <span>{status.message}</span>
              <button
                type="button"
                className="vrm-retry-button"
                onClick={() => setRetryToken((value) => value + 1)}
              >
                <RefreshCw size={12} /> Retry
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}
