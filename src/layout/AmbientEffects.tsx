import { useEffect, useRef } from "react";
import { ambientScheduleAt } from "./ambientCycle";
import { createFallingEffects } from "./fallingEffects";
import { createSmokeSimulation, smokePalettes, type SmokePoint } from "./smokeSimulation";

const frameInterval = 1000 / 36;

export function AmbientEffects() {
  const layerRef = useRef<HTMLDivElement>(null);
  const smokeRef = useRef<HTMLCanvasElement>(null);
  const fallingRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const layer = layerRef.current;
    const smokeCanvas = smokeRef.current;
    const fallingCanvas = fallingRef.current;
    const smokeContext = smokeCanvas?.getContext("2d");
    const fallingContext = fallingCanvas?.getContext("2d");
    if (!layer || !smokeCanvas || !fallingCanvas || !smokeContext || !fallingContext) return;

    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const header = layer.parentElement?.querySelector("header");
    const drawFalling = createFallingEffects(fallingContext);
    let cursor: SmokePoint | null = null;
    let smokeBounds = smokeCanvas.getBoundingClientRect();
    let sceneBounds = layer.getBoundingClientRect();
    let headerHeight = header?.offsetHeight ?? 0;
    let stepSmoke: ReturnType<typeof createSmokeSimulation> | undefined;
    let smokeTime = 0;
    let frame = 0;
    let lastFrame = 0;
    let previousSchedule: ReturnType<typeof ambientScheduleAt> | undefined;

    const resize = () => {
      sceneBounds = layer.getBoundingClientRect();
      smokeBounds = smokeCanvas.getBoundingClientRect();
      headerHeight = header?.offsetHeight ?? 0;
      if (!sceneBounds.width || !sceneBounds.height) return;

      const scale = Math.min(1, 1600 / sceneBounds.width, 1000 / sceneBounds.height);
      const fallingWidth = Math.max(1, Math.round(sceneBounds.width * scale));
      const fallingHeight = Math.max(1, Math.round(sceneBounds.height * scale));
      if (fallingCanvas.width !== fallingWidth) fallingCanvas.width = fallingWidth;
      if (fallingCanvas.height !== fallingHeight) fallingCanvas.height = fallingHeight;

      if (!smokeBounds.width || !smokeBounds.height) return;
      const cellSize = Math.max(5, smokeBounds.width / 320, smokeBounds.height / 64);
      const columns = Math.max(2, Math.ceil(smokeBounds.width / cellSize));
      const rows = Math.max(2, Math.ceil(smokeBounds.height / cellSize));
      if (stepSmoke && smokeCanvas.width === columns && smokeCanvas.height === rows) return;
      smokeCanvas.width = columns;
      smokeCanvas.height = rows;
      stepSmoke = createSmokeSimulation(smokeContext, columns, rows);
    };

    const syncSchedule = () => {
      const schedule = ambientScheduleAt(Date.now());
      if (schedule.effect !== previousSchedule?.effect) {
        layer.style.setProperty("--fog-color", smokePalettes[schedule.effect].fogColor);
      }
      if (schedule.smoke !== previousSchedule?.smoke) {
        layer.style.setProperty("--smoke-opacity", String(schedule.smoke));
        layer.style.setProperty("--fall-opacity", String(schedule.falling));
        layer.style.setProperty("--fog-play-state", schedule.smoke > 0 ? "running" : "paused");
      }
      previousSchedule = schedule;
      return schedule;
    };

    const animate = (now: number) => {
      frame = requestAnimationFrame(animate);
      if (now - lastFrame < frameInterval) return;
      lastFrame = now - ((now - lastFrame) % frameInterval);
      const schedule = syncSchedule();

      if (schedule.smoke > 0 && stepSmoke) {
        smokeTime += frameInterval / 1000;
        const position = cursor && smokeBounds.width && smokeBounds.height ? {
          x: (cursor.x - smokeBounds.left) * smokeCanvas.width / smokeBounds.width,
          y: (cursor.y - smokeBounds.top) * smokeCanvas.height / smokeBounds.height,
        } : null;
        stepSmoke(smokeTime, position, smokePalettes[schedule.effect]);
      }
      if (schedule.falling > 0) {
        drawFalling(schedule.effect, now / 1000, sceneBounds.width, sceneBounds.height, headerHeight);
      }
    };

    function updateAnimation() {
      cancelAnimationFrame(frame);
      frame = 0;
      syncSchedule();
      if (motion.matches || document.hidden) return;
      resize();
      lastFrame = performance.now();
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
      <canvas ref={fallingRef} className="ambient-falling" />
    </div>
  );
}
