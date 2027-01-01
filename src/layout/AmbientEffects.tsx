import { useEffect, useRef } from "react";
import { ambientMixAt } from "./ambientCycle";
import { createMapleLeaves } from "./mapleLeaves";
import { createSmokeSimulation, type SmokePoint } from "./smokeSimulation";

const frameInterval = 1000 / 36;

export function AmbientEffects() {
  const layerRef = useRef<HTMLDivElement>(null);
  const smokeRef = useRef<HTMLCanvasElement>(null);
  const mapleRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const layer = layerRef.current;
    const smokeCanvas = smokeRef.current;
    const mapleCanvas = mapleRef.current;
    const smokeContext = smokeCanvas?.getContext("2d");
    const mapleContext = mapleCanvas?.getContext("2d");
    if (!layer || !smokeCanvas || !mapleCanvas || !smokeContext || !mapleContext) return;

    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const header = layer.parentElement?.querySelector("header");
    const drawMaples = createMapleLeaves(mapleContext);
    let cursor: SmokePoint | null = null;
    let smokeBounds = smokeCanvas.getBoundingClientRect();
    let sceneBounds = layer.getBoundingClientRect();
    let headerHeight = header?.offsetHeight ?? 0;
    let stepSmoke: ReturnType<typeof createSmokeSimulation> | undefined;
    let smokeTime = 0;
    let frame = 0;
    let lastFrame = 0;
    let runStart = 0;
    let elapsedBeforePause = 0;
    let lastSmokeOpacity = 1;

    const resize = () => {
      sceneBounds = layer.getBoundingClientRect();
      smokeBounds = smokeCanvas.getBoundingClientRect();
      headerHeight = header?.offsetHeight ?? 0;
      if (!sceneBounds.width || !sceneBounds.height) return;

      const scale = Math.min(1, 1600 / sceneBounds.width, 1000 / sceneBounds.height);
      const leafWidth = Math.max(1, Math.round(sceneBounds.width * scale));
      const leafHeight = Math.max(1, Math.round(sceneBounds.height * scale));
      if (mapleCanvas.width !== leafWidth) mapleCanvas.width = leafWidth;
      if (mapleCanvas.height !== leafHeight) mapleCanvas.height = leafHeight;

      if (!smokeBounds.width || !smokeBounds.height) return;
      const cellSize = Math.max(5, smokeBounds.width / 320, smokeBounds.height / 64);
      const columns = Math.max(2, Math.ceil(smokeBounds.width / cellSize));
      const rows = Math.max(2, Math.ceil(smokeBounds.height / cellSize));
      if (stepSmoke && smokeCanvas.width === columns && smokeCanvas.height === rows) return;
      smokeCanvas.width = columns;
      smokeCanvas.height = rows;
      stepSmoke = createSmokeSimulation(smokeContext, columns, rows);
    };

    const animate = (now: number) => {
      frame = requestAnimationFrame(animate);
      if (now - lastFrame < frameInterval) return;
      lastFrame = now - ((now - lastFrame) % frameInterval);
      const elapsed = elapsedBeforePause + now - runStart;
      const mix = ambientMixAt(elapsed);
      if (mix.smoke !== lastSmokeOpacity) {
        layer.style.setProperty("--smoke-opacity", String(mix.smoke));
        layer.style.setProperty("--leaf-opacity", String(mix.leaves));
        layer.style.setProperty("--fog-play-state", mix.smoke > 0 ? "running" : "paused");
        lastSmokeOpacity = mix.smoke;
      }

      if (mix.smoke > 0 && stepSmoke) {
        smokeTime += frameInterval / 1000;
        const position = cursor && smokeBounds.width && smokeBounds.height ? {
          x: (cursor.x - smokeBounds.left) * smokeCanvas.width / smokeBounds.width,
          y: (cursor.y - smokeBounds.top) * smokeCanvas.height / smokeBounds.height,
        } : null;
        stepSmoke(smokeTime, position);
      }
      if (mix.leaves > 0) drawMaples(elapsed / 1000, sceneBounds.width, sceneBounds.height, headerHeight);
    };

    function updateAnimation() {
      const now = performance.now();
      if (frame) {
        elapsedBeforePause += now - runStart;
        cancelAnimationFrame(frame);
        frame = 0;
      }
      if (motion.matches || document.hidden) return;
      resize();
      runStart = lastFrame = now;
      frame = requestAnimationFrame(animate);
    }

    function trackCursor(event: PointerEvent) {
      if (event.pointerType !== "touch") cursor = { x: event.clientX, y: event.clientY };
    }

    function clearCursor() { cursor = null; }

    function leaveWindow(event: PointerEvent) {
      if (!event.relatedTarget) clearCursor();
    }

    const observer = new ResizeObserver(resize);
    observer.observe(layer);
    if (header) observer.observe(header);
    window.addEventListener("pointermove", trackCursor, { passive: true });
    window.addEventListener("pointerout", leaveWindow);
    window.addEventListener("blur", clearCursor);
    document.addEventListener("visibilitychange", updateAnimation);
    motion.addEventListener("change", updateAnimation);
    updateAnimation();

    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
      window.removeEventListener("pointermove", trackCursor);
      window.removeEventListener("pointerout", leaveWindow);
      window.removeEventListener("blur", clearCursor);
      document.removeEventListener("visibilitychange", updateAnimation);
      motion.removeEventListener("change", updateAnimation);
    };
  }, []);

  return (
    <div ref={layerRef} className="ambient-effects" aria-hidden="true">
      <div className="ambient-fog"><span /><span /><span /></div>
      <canvas ref={smokeRef} className="ambient-smoke" />
      <canvas ref={mapleRef} className="ambient-maple" />
    </div>
  );
}
