import type {
  DirectionalLight,
  HemisphereLight,
  Object3D,
  PerspectiveCamera,
  Scene,
  WebGLRenderer,
} from "three";
import type { VRM } from "@pixiv/three-vrm";
import {
  clampPixelRatio,
  formatVrmVersion,
  nextBlinkDelay,
  blinkWeightAt,
  pickExpressionName,
  relaxedArmOffsets,
  VRM_BLINK_CANDIDATES,
  VRM_EMOTION_CANDIDATES,
  VRM_EXPRESSION_OPTIONS,
  VRM_MOUTH_CANDIDATES,
  type VrmExpressionPreset,
} from "./vrm";
import {
  resolveStageBackground,
  type StageLightTheme,
} from "./stageBackgrounds";

export type VrmViewportStatus =
  | { state: "loading" }
  | { state: "ready"; vrmVersion: string; expressionCount: number }
  | { state: "error"; message: string };

export type VrmSceneOptions = {
  canvas: HTMLCanvasElement;
  onStatus?: (status: VrmViewportStatus) => void;
  reducedMotion?: boolean;
  /** Hard cap for devicePixelRatio. Defaults to 2. */
  maxPixelRatio?: number;
  /** Lighting preset that matches the selected CSS background. */
  theme?: StageLightTheme;
};

type RestRotation = { x: number; y: number; z: number };
type Vec3 = { x: number; y: number; z: number };
type BoneName =
  | "hips"
  | "spine"
  | "chest"
  | "upperChest"
  | "neck"
  | "head"
  | "leftUpperArm"
  | "leftLowerArm"
  | "rightUpperArm"
  | "rightLowerArm";

const FRAME_INTERVAL_MS = 1000 / 30;
const BLINK_DURATION_SECONDS = 0.16;
const EMOTION_SMOOTHING = 9;
const MOUTH_SMOOTHING = 18;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function readRestRotation(bone: Object3D | null, target: Map<Object3D, RestRotation>) {
  if (!bone) return;
  target.set(bone, { x: bone.rotation.x, y: bone.rotation.y, z: bone.rotation.z });
}

function applyOffset(bone: Object3D | null, rest: RestRotation | undefined, x = 0, y = 0, z = 0) {
  if (!bone || !rest) return;
  bone.rotation.set(rest.x + x, rest.y + y, rest.z + z);
}

/**
 * Owns one WebGL renderer and one VRM scene. The class is created lazily by
 * VrmViewport, so the ordinary chat path never imports Three.js.
 */
export class VrmSceneController {
  private readonly THREE: typeof import("three");
  private readonly VRMUtils: typeof import("@pixiv/three-vrm").VRMUtils;
  private readonly renderer: WebGLRenderer;
  private readonly scene: Scene;
  private readonly camera: PerspectiveCamera;
  private readonly canvas: HTMLCanvasElement;
  private readonly lookAtTarget: Object3D;
  private readonly onStatus?: (status: VrmViewportStatus) => void;
  private readonly reducedMotion: boolean;
  private readonly maxPixelRatio: number;
  private readonly restPose = new Map<Object3D, RestRotation>();
  private readonly expressionWeights = new Map<string, number>();
  private readonly availableExpressions = new Set<string>();
  private readonly hemisphere: HemisphereLight;
  private readonly keyLight: DirectionalLight;
  private readonly rimLight: DirectionalLight;

  private vrm: VRM | null = null;
  private frameHandle: number | null = null;
  private lastFrameTime = 0;
  private elapsed = 0;
  private active = false;
  private disposed = false;
  private loadToken = 0;
  private speaking = false;
  private expressionPreset: VrmExpressionPreset = "neutral";
  private blinkExpressionName: string | null = null;
  private blinkStartedAt: number | null = null;
  private nextBlinkAt = nextBlinkDelay();
  private headPosition: Vec3 = { x: 0, y: 1.4, z: 0 };
  private width = 1;
  private height = 1;

  private constructor(
    THREE: typeof import("three"),
    VRMUtils: typeof import("@pixiv/three-vrm").VRMUtils,
    options: VrmSceneOptions,
  ) {
    this.THREE = THREE;
    this.VRMUtils = VRMUtils;
    this.canvas = options.canvas;
    this.onStatus = options.onStatus;
    this.reducedMotion = options.reducedMotion ?? false;
    this.maxPixelRatio = options.maxPixelRatio ?? 2;

    this.renderer = new THREE.WebGLRenderer({
      canvas: options.canvas,
      alpha: true,
      antialias: true,
      powerPreference: "low-power",
      preserveDrawingBuffer: false,
    });
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    this.renderer.setClearColor(0x000000, 0);
    this.renderer.setPixelRatio(
      clampPixelRatio(globalThis.devicePixelRatio ?? 1, this.maxPixelRatio),
    );

    this.scene = new THREE.Scene();
    this.camera = new THREE.PerspectiveCamera(32, 1, 0.05, 100);
    this.camera.position.set(0, 1.1, 3.4);

    const hemisphere = new THREE.HemisphereLight(0xf6efff, 0x392f4d, 1.25);
    this.scene.add(hemisphere);

    const keyLight = new THREE.DirectionalLight(0xffffff, 1.75);
    keyLight.position.set(1.4, 3.2, 2.4);
    this.scene.add(keyLight);

    const rimLight = new THREE.DirectionalLight(0xb99bff, 0.85);
    rimLight.position.set(-1.8, 2.1, -1.2);
    this.scene.add(rimLight);

    this.hemisphere = hemisphere;
    this.keyLight = keyLight;
    this.rimLight = rimLight;
    this.applyTheme(options.theme ?? resolveStageBackground().theme);

    this.lookAtTarget = new THREE.Object3D();
    this.lookAtTarget.position.set(0, 1.45, 1.3);
    this.scene.add(this.lookAtTarget);

    this.canvas.addEventListener("webglcontextlost", this.handleContextLost);
  }

  static async create(options: VrmSceneOptions): Promise<VrmSceneController> {
    const THREE = await import("three");
    const { VRMUtils } = await import("@pixiv/three-vrm");
    return new VrmSceneController(THREE, VRMUtils, options);
  }

  async load(assetUrl: string): Promise<void> {
    if (this.disposed) return;
    const token = ++this.loadToken;
    this.onStatus?.({ state: "loading" });

    const { GLTFLoader } = await import("three/examples/jsm/loaders/GLTFLoader.js");
    const { VRMLoaderPlugin } = await import("@pixiv/three-vrm");
    const loader = new GLTFLoader();
    loader.register((parser) => new VRMLoaderPlugin(parser));

    let gltf: Awaited<ReturnType<typeof loader.loadAsync>>;
    try {
      gltf = await loader.loadAsync(assetUrl);
    } catch (error) {
      this.onStatus?.({
        state: "error",
        message:
          error instanceof Error
            ? `Could not load this VRM: ${error.message}`
            : "Could not load this VRM file.",
      });
      throw error;
    }

    if (token !== this.loadToken || this.disposed) {
      this.VRMUtils.deepDispose(gltf.scene);
      return;
    }

    const vrm = gltf.userData.vrm as VRM | undefined;
    if (!vrm) {
      this.VRMUtils.deepDispose(gltf.scene);
      const message = "This file is a glTF model but not a VRM avatar.";
      this.onStatus?.({ state: "error", message });
      throw new Error(message);
    }

    this.disposeModel();
    this.clearExpressionState();

    try {
      this.VRMUtils.removeUnnecessaryVertices(gltf.scene);
      this.VRMUtils.combineSkeletons(gltf.scene);
      this.VRMUtils.combineMorphs(vrm);
    } catch {
      // These are optimizations. A model still renders if one of them cannot run.
    }

    this.VRMUtils.rotateVRM0(vrm);
    this.vrm = vrm;
    this.scene.add(vrm.scene);

    this.captureRestPose(vrm);
    this.configureExpressions(vrm);
    this.configureLookAt(vrm);
    this.frameModel(vrm);

    this.expressionPreset = "neutral";
    this.blinkStartedAt = null;
    this.nextBlinkAt = this.elapsed + nextBlinkDelay();
    this.onStatus?.({
      state: "ready",
      vrmVersion: formatVrmVersion(vrm.meta?.metaVersion),
      expressionCount: this.availableExpressions.size,
    });
    this.renderFrame();
  }

  setActive(active: boolean) {
    if (this.disposed || this.active === active) return;
    this.active = active;
    if (active) {
      this.lastFrameTime = performance.now();
      this.startLoop();
    } else {
      this.stopLoop();
    }
  }

  setSpeaking(speaking: boolean) {
    if (this.speaking === speaking) return;
    this.speaking = speaking;
    if (!speaking) {
      for (const name of VRM_MOUTH_CANDIDATES) {
        this.expressionWeights.set(name, 0);
        this.vrm?.expressionManager?.setValue(name, 0);
      }
    }
  }

  setExpression(preset: VrmExpressionPreset) {
    this.expressionPreset = preset;
  }

  /** Re-lights the scene to match the selected stage background. */
  setTheme(theme: StageLightTheme) {
    if (this.disposed) return;
    this.applyTheme(theme);
    if (!this.active) this.renderFrame();
  }

  private applyTheme(theme: StageLightTheme) {
    this.hemisphere.color.setHex(theme.skyColor);
    this.hemisphere.groundColor.setHex(theme.groundColor);
    this.hemisphere.intensity = theme.hemisphereIntensity;
    this.keyLight.color.setHex(theme.keyColor);
    this.keyLight.intensity = theme.keyIntensity;
    this.rimLight.color.setHex(theme.rimColor);
    this.rimLight.intensity = theme.rimIntensity;
  }

  /** nx and ny are normalized pointer coordinates in -1..1, with the top at -1. */
  setLookAtPointer(nx: number, ny: number) {
    if (!this.vrm?.lookAt) return;
    const x = clamp(nx, -1, 1);
    const y = clamp(ny, -1, 1);
    this.lookAtTarget.position.set(
      this.headPosition.x + x * 0.8,
      this.headPosition.y - y * 0.35,
      this.headPosition.z + 1.2,
    );
  }

  resetLookAt() {
    this.lookAtTarget.position.set(
      this.headPosition.x,
      this.headPosition.y + 0.03,
      this.headPosition.z + 1.2,
    );
  }

  resize(width: number, height: number) {
    if (this.disposed) return;
    this.width = Math.max(1, Math.round(width));
    this.height = Math.max(1, Math.round(height));
    this.renderer.setSize(this.width, this.height, false);
    this.camera.aspect = this.width / this.height;
    this.camera.updateProjectionMatrix();
    if (!this.active) this.renderFrame();
  }

  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.loadToken += 1;
    this.active = false;
    this.stopLoop();
    if (this.canvas) {
      this.canvas.removeEventListener("webglcontextlost", this.handleContextLost);
    }
    this.disposeModel();
    this.scene.remove(this.lookAtTarget);
    this.renderer.renderLists.dispose();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }

  private readonly handleContextLost = (event: Event) => {
    event.preventDefault();
    this.stopLoop();
    this.onStatus?.({
      state: "error",
      message: "The graphics context was lost. Reopen the avatar to try again.",
    });
  };

  private captureRestPose(vrm: VRM) {
    const humanoid = vrm.humanoid;
    const bones = [
      "hips",
      "spine",
      "chest",
      "upperChest",
      "neck",
      "head",
      "leftUpperArm",
      "leftLowerArm",
      "rightUpperArm",
      "rightLowerArm",
    ] as const;
    for (const name of bones) {
      readRestRotation(humanoid.getNormalizedBoneNode(name), this.restPose);
    }
  }

  private configureExpressions(vrm: VRM) {
    const manager = vrm.expressionManager;
    if (!manager) return;
    for (const name of Object.keys(manager.expressionMap)) {
      this.availableExpressions.add(name);
    }
    this.blinkExpressionName = pickExpressionName(
      this.availableExpressions,
      VRM_BLINK_CANDIDATES,
    );
    for (const name of [
      ...VRM_EMOTION_CANDIDATES,
      ...VRM_MOUTH_CANDIDATES,
      ...VRM_BLINK_CANDIDATES,
    ]) {
      this.expressionWeights.set(name, 0);
    }
  }

  private configureLookAt(vrm: VRM) {
    const head = vrm.humanoid.getNormalizedBoneNode("head");
    if (head) {
      vrm.scene.updateMatrixWorld(true);
      const world = new this.THREE.Vector3();
      head.getWorldPosition(world);
      this.headPosition = { x: world.x, y: world.y, z: world.z };
    }
    if (vrm.lookAt) {
      vrm.lookAt.target = this.lookAtTarget;
      vrm.lookAt.autoUpdate = true;
    }
    this.resetLookAt();
  }

  private frameModel(vrm: VRM) {
    const box = new this.THREE.Box3().setFromObject(vrm.scene);
    const size = box.getSize(new this.THREE.Vector3());
    const center = box.getCenter(new this.THREE.Vector3());
    const height = Math.max(size.y, 0.8);

    // Frame head-and-shoulders rather than the whole body: the stage is a
    // portrait rail, and a tiny full-body figure reads as a viewer, not a
    // companion. Anchor on the model's own center so avatars authored off
    // the origin still sit in the middle of the stage.
    const visibleHeight = height * 0.72;
    const focusY = box.min.y + height * 0.8;
    const fovRadians = (this.camera.fov * Math.PI) / 180;
    const distance = visibleHeight / 2 / Math.tan(fovRadians / 2);

    this.camera.position.set(
      center.x,
      focusY - visibleHeight * 0.06,
      center.z + distance,
    );
    this.camera.lookAt(center.x, focusY, center.z);
    this.camera.updateProjectionMatrix();
  }

  private startLoop() {
    if (this.frameHandle !== null || this.disposed || !this.active) return;
    this.lastFrameTime = performance.now();
    this.frameHandle = requestAnimationFrame(this.tick);
  }

  private stopLoop() {
    if (this.frameHandle !== null) {
      cancelAnimationFrame(this.frameHandle);
      this.frameHandle = null;
    }
  }

  private readonly tick = (now: number) => {
    this.frameHandle = null;
    if (this.disposed || !this.active) return;

    const elapsedMs = now - this.lastFrameTime;
    if (elapsedMs < FRAME_INTERVAL_MS) {
      this.frameHandle = requestAnimationFrame(this.tick);
      return;
    }

    const delta = Math.min(elapsedMs / 1000, 0.1);
    this.lastFrameTime = now;
    this.elapsed += delta;
    this.updateAnimation(delta);
    this.renderer.render(this.scene, this.camera);
    if (!this.disposed && this.active) {
      this.frameHandle = requestAnimationFrame(this.tick);
    }
  };

  private updateAnimation(delta: number) {
    const vrm = this.vrm;
    if (!vrm) return;

    if (!this.reducedMotion) {
      this.updateIdlePose(vrm);
    } else {
      // The normalized humanoid rig sits at a T-pose until something poses it,
      // so even the reduced-motion path needs one relaxed arm pose.
      this.applyRelaxedArms(vrm, 0, 0);
    }
    this.updateEmotion(delta);
    this.updateBlink(delta);
    this.updateMouth(delta);
    vrm.update(delta);
  }

  private updateIdlePose(vrm: VRM) {
    const breathe = Math.sin(this.elapsed * 1.25);
    const sway = Math.sin(this.elapsed * 0.52);
    const headSway = Math.sin(this.elapsed * 0.31);
    const tilt = Math.sin(this.elapsed * 0.73);

    this.applyBoneOffset(vrm, "chest", breathe * 0.012, 0, 0);
    this.applyBoneOffset(vrm, "spine", breathe * 0.006, sway * 0.018, 0);
    this.applyBoneOffset(vrm, "hips", 0, sway * 0.022, sway * 0.012);
    this.applyBoneOffset(vrm, "neck", breathe * 0.008, headSway * 0.04, 0);
    this.applyBoneOffset(vrm, "head", breathe * 0.009, headSway * 0.055, tilt * 0.012);
    this.applyRelaxedArms(vrm, breathe, sway);
  }

  /**
   * three-vrm rebuilds a normalized humanoid rig at identity rotations, which
   * renders as a T-pose. Lowering the upper arms turns it into the relaxed
   * A-pose a companion should stand in.
   */
  private applyRelaxedArms(vrm: VRM, breathe: number, sway: number) {
    const arms = relaxedArmOffsets(breathe, sway);
    for (const [name, offset] of Object.entries(arms)) {
      this.applyBoneOffset(vrm, name as BoneName, offset.x, offset.y, offset.z);
    }
  }

  private applyBoneOffset(
    vrm: VRM,
    name: BoneName,
    x = 0,
    y = 0,
    z = 0,
  ) {
    const bone = vrm.humanoid.getNormalizedBoneNode(name);
    applyOffset(bone, bone ? this.restPose.get(bone) : undefined, x, y, z);
  }

  private updateEmotion(delta: number) {
    const option = VRM_EXPRESSION_OPTIONS.find((item) => item.id === this.expressionPreset);
    const activeNames = new Set(option?.candidates ?? []);
    for (const name of VRM_EMOTION_CANDIDATES) {
      this.smoothExpression(name, activeNames.has(name) ? 1 : 0, delta, EMOTION_SMOOTHING);
    }
  }

  private updateBlink(delta: number) {
    if (!this.blinkExpressionName) return;

    if (this.elapsed >= this.nextBlinkAt) {
      this.blinkStartedAt = this.elapsed;
      this.nextBlinkAt = this.elapsed + nextBlinkDelay();
    }

    let weight = 0;
    if (this.blinkStartedAt !== null) {
      const progress = (this.elapsed - this.blinkStartedAt) / BLINK_DURATION_SECONDS;
      if (progress >= 1) {
        this.blinkStartedAt = null;
      } else {
        weight = blinkWeightAt(progress);
      }
    }

    const current = this.expressionWeights.get(this.blinkExpressionName) ?? 0;
    const factor = 1 - Math.exp(-32 * delta);
    const next = current + (weight - current) * factor;
    this.expressionWeights.set(this.blinkExpressionName, next);
    this.vrm?.expressionManager?.setValue(this.blinkExpressionName, next);
  }

  private updateMouth(delta: number) {
    const manager = this.vrm?.expressionManager;
    if (!manager) return;

    const desired = new Map<string, number>();
    if (this.speaking && !this.reducedMotion) {
      const phase = Math.floor(this.elapsed * 6.5) % 3;
      const names = ["aa", "oh", "ee"];
      const chosen = names[phase] ?? "aa";
      if (this.availableExpressions.has(chosen)) {
        const amplitude = 0.18 + 0.42 * (0.5 + 0.5 * Math.sin(this.elapsed * 11.5));
        desired.set(chosen, amplitude);
      }
    }

    for (const name of VRM_MOUTH_CANDIDATES) {
      if (!this.availableExpressions.has(name)) continue;
      this.smoothExpression(name, desired.get(name) ?? 0, delta, MOUTH_SMOOTHING);
    }
  }

  private smoothExpression(name: string, target: number, delta: number, speed: number) {
    if (!this.availableExpressions.has(name)) return;
    const current = this.expressionWeights.get(name) ?? 0;
    const factor = 1 - Math.exp(-speed * delta);
    const next = current + (target - current) * factor;
    this.expressionWeights.set(name, next);
    this.vrm?.expressionManager?.setValue(name, next);
  }

  private clearExpressionState() {
    this.availableExpressions.clear();
    this.expressionWeights.clear();
    this.blinkExpressionName = null;
    this.blinkStartedAt = null;
    this.restPose.clear();
  }

  private disposeModel() {
    const vrm = this.vrm;
    if (!vrm) return;
    this.vrm = null;
    try {
      vrm.expressionManager?.resetValues();
    } catch {
      // A partially initialized model may not have a usable expression manager.
    }
    this.scene.remove(vrm.scene);
    try {
      this.VRMUtils.deepDispose(vrm.scene);
    } catch {
      // The renderer is still disposed below even if model cleanup fails.
    }
    this.clearExpressionState();
  }

  private renderFrame() {
    if (this.disposed) return;
    this.updateAnimation(0);
    this.renderer.render(this.scene, this.camera);
  }
}
