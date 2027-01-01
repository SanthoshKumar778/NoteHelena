import type { AmbientEffect } from "./ambientCycle";

const settings = {
  maple: { count: 17, size: 29, speed: 82, drift: 47 },
  snow: { count: 36, size: 19, speed: 57, drift: 27 },
  cherry: { count: 24, size: 24, speed: 65, drift: 49 },
  bellflower: { count: 21, size: 26, speed: 63, drift: 31 },
  "blue-flower": { count: 21, size: 24, speed: 70, drift: 37 },
  firefly: { count: 30, size: 27, speed: 46, drift: 28 },
} satisfies Record<AmbientEffect, { count: number; size: number; speed: number; drift: number }>;

const mapleShape = "M0-11 1.65-7.3 3.25-8.55 3.4-4.55 5.7-5.3 6.65-8 7.55-5.5 10.95-5.85 9.65-3.45 11.35-2.9 8.8-.55 9.85.75 5.45 2.65 5.95 4.25 1 3.95 .65 6.2-.55 6.2-.65 4.1-5.8 4.35-5.25 2.75-9.7.85-8.6-.5-11.05-2.85-9.55-3.4-10.7-5.7-7.4-5.45-6.55-7.85-5.55-5.25-3.4-4.6-3.1-8.3-1.6-7.25Z";
const mapleVeins = "M0 8.6Q.4 4.4 0-7.35M0 3.6Q3.1 1.05 8.1-3.6M0 3.6Q-3.1 1.1-8-3.55M0 1.9 2.15-3.4M0 1.9-2.15-3.4";
const cherryPetal = "M0 2C-6 1-7-5-4-9Q-2-12 0-9Q2-12 4-9C7-5 6 1 0 2Z";
const bluePetal = "M0 1Q-5-4-2-9Q0-13 2-9Q5-4 0 1Z";
const bellflower = "M-2-7C-5-6-6-3-7 3L-10 6Q-6 9-4 6Q-1 10 2 7Q6 9 9 6L7 3C6-2 5-6 2-7Z";
const snowBranch = "M0 0V-10M-2.7-7.7 0-4.8 2.7-7.7";

function spriteFor(effect: AmbientEffect) {
  const sprite = document.createElement("canvas");
  sprite.width = sprite.height = 64;
  const context = sprite.getContext("2d");
  if (!context) return sprite;
  context.translate(32, 32);
  context.scale(2.5, 2.5);
  context.lineCap = "round";
  context.lineJoin = "round";

  const fillGradient = (colors: readonly string[], x = 0) => {
    const tint = context.createLinearGradient(-x, -10, x, 7);
    colors.forEach((color, index) => tint.addColorStop(index / (colors.length - 1), color));
    context.fillStyle = tint;
  };

  switch (effect) {
    case "maple":
      fillGradient(["#eea271", "#c86643", "#883528"], 6);
      context.fill(new Path2D(mapleShape));
      context.strokeStyle = "#f7be8caa";
      context.lineWidth = 0.75;
      context.stroke(new Path2D(mapleVeins));
      break;
    case "snow": {
      const branch = new Path2D(snowBranch);
      context.strokeStyle = "#eff9ff";
      context.lineWidth = 0.96;
      for (let i = 0; i < 6; i++) {
        context.stroke(branch);
        context.rotate(Math.PI / 3);
      }
      break;
    }
    case "cherry":
    case "blue-flower": {
      const blue = effect === "blue-flower";
      const petal = new Path2D(blue ? bluePetal : cherryPetal);
      fillGradient(blue ? ["#69c9ff", "#4587f9", "#3152cf"] : ["#ffe5ea", "#f2b2cb", "#c779a3"]);
      for (let i = 0; i < 5; i++) {
        context.fill(petal);
        context.rotate(2 * Math.PI / 5);
      }
      context.beginPath();
      context.arc(0, 0, 2, 0, 2 * Math.PI);
      context.fillStyle = blue ? "#b6e9ff" : "#ffedc8";
      context.fill();
      break;
    }
    case "bellflower":
      context.strokeStyle = "#8eaa63";
      context.lineWidth = 1.35;
      context.stroke(new Path2D("M-1-7Q-2-10 3-11"));
      fillGradient(["#7554b4", "#aa7ae0", "#ead3ff"], 4);
      context.fill(new Path2D(bellflower));
      context.strokeStyle = "#edc4ff88";
      context.lineWidth = 0.65;
      context.stroke(new Path2D("M-3-4Q-2 2-4 6M2-4Q1 1 2 7"));
      break;
    case "firefly": {
      const glow = context.createRadialGradient(0, 0, 0, 0, 0, 11);
      glow.addColorStop(0, "#fffce6");
      glow.addColorStop(0.10, "#fff6b3");
      glow.addColorStop(0.23, "#ffd367dd");
      glow.addColorStop(0.48, "#f6a9425c");
      glow.addColorStop(1, "#f3973200");
      context.fillStyle = glow;
      context.fillRect(-12, -12, 24, 24);
      break;
    }
  }
  return sprite;
}

export function createFallingEffects(context: CanvasRenderingContext2D) {
  const sprites = new Map<AmbientEffect, HTMLCanvasElement>();
  const particles = Array.from({ length: settings.snow.count }, (_, index) => ({
    startX: (((index * 11) % settings.snow.count) + Math.random()) / settings.snow.count,
    startY: Math.random(),
    phase: Math.random() * 2 * Math.PI,
    size: 0.62 + Math.random() * 0.64,
    speed: 0.72 + Math.random() * 0.56,
    tilt: Math.random() * 2 * Math.PI,
  }));

  return function draw(effect: AmbientEffect, time: number, width: number, height: number, top: number) {
    if (width <= 0 || height <= top) return;
    let sprite = sprites.get(effect);
    if (!sprite) {
      sprite = spriteFor(effect);
      sprites.set(effect, sprite);
    }
    const style = settings[effect];
    const count = Math.round(style.count * Math.max(0.5, Math.min(1, width / 1200)));
    const fall = height - top + 56;
    const horizontalRange = width + 90;
    const firefly = effect === "firefly";
    const flutter = effect !== "snow" && !firefly;

    context.setTransform(context.canvas.width / width, 0, 0, context.canvas.height / height, 0, 0);
    context.clearRect(0, 0, width, height);
    for (let index = 0; index < count; index++) {
      const particle = particles[index];
      const breeze = time * 1.14 + particle.phase;
      const y = (particle.startY * fall + style.speed * particle.speed * time) % fall - 19;
      const x = (particle.startX * horizontalRange + time * 6) % horizontalRange - 45 + style.drift * Math.sin(breeze);
      const fade = Math.min(1, y / 30, (fall - 26 - y) / 42);
      if (fade <= 0) continue;

      const glow = firefly ? 0.54 + 0.38 * (0.5 + 0.5 * Math.sin(time * 2.9 + particle.phase)) : 0.88;
      const size = style.size * particle.size;
      context.save();
      context.globalAlpha = fade * glow;
      context.translate(x, top + y + (firefly ? 5 * Math.sin(breeze * 1.3) : 0));
      context.rotate(particle.tilt + 0.66 * Math.sin(time * 1.78 + particle.phase) + time * 0.16);
      if (flutter) context.scale(0.69 + 0.31 * Math.cos(time * 2.05 + particle.phase) ** 2, 1);
      context.drawImage(sprite, -size / 2, -size / 2, size, size);
      context.restore();
    }
  };
}
