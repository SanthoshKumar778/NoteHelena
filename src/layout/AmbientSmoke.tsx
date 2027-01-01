import { useEffect, useRef } from "react";
import { createSmokeSimulation, type SmokePoint } from "./smokeSimulation";

const frameInterval = 1000 / 36;

export function AmbientSmoke() {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    const context = canvas?.getContext("2d");
    if (!canvas || !context) return;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    let cursor: SmokePoint | null = null;
    let bounds = canvas.getBoundingClientRect();
    let step: ReturnType<typeof createSmokeSimulation> | undefined;
    let frame = 0;
    let lastFrame = 0;
    let time = 0;

    function resize() {
      const surface = canvasRef.current;
      if (!surface || !context) return;
      bounds = surface.getBoundingClientRect();
      if (!bounds.width || !bounds.height) return;
      const cellSize = Math.max(5, bounds.width / 320, bounds.height / 64);
      const width = Math.max(2, Math.ceil(bounds.width / cellSize));
      const height = Math.max(2, Math.ceil(bounds.height / cellSize));
      if (step && surface.width === width && surface.height === height) return;
      surface.width = width;
      surface.height = height;
      step = createSmokeSimulation(context, width, height);
    }

    function animate(now: number) {
      frame = requestAnimationFrame(animate);
      if (now - lastFrame < frameInterval) return;
      lastFrame = now - ((now - lastFrame) % frameInterval);
      time += frameInterval / 1000;
      if (cursor && canvas && bounds.width && bounds.height) {
        step?.(time, {
          x: (cursor.x - bounds.left) * canvas.width / bounds.width,
          y: (cursor.y - bounds.top) * canvas.height / bounds.height,
        });
      } else {
        step?.(time, null);
      }
    }

    function updateAnimation() {
      cancelAnimationFrame(frame);
      frame = 0;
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
    observer.observe(canvas);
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

  return <canvas ref={canvasRef} className="ambient-smoke" aria-hidden="true" />;
}
