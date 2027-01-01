import type { AmbientEffect } from "./ambientCycle";

export type SmokePoint = { x: number; y: number };
type Channels = readonly [number, number, number];
type SmokePalette = { fogColor: string; shade: Channels; variation: Channels; highlight: Channels };

export const smokePalettes: Record<AmbientEffect, SmokePalette> = {
  maple: { fogColor: "#ba7746", shade: [180, 117, 75], variation: [39, 35, 29], highlight: [12, 12, 10] },
  snow: { fogColor: "#9eb8d0", shade: [111, 137, 165], variation: [46, 46, 47], highlight: [25, 25, 26] },
  cherry: { fogColor: "#d89cb2", shade: [152, 92, 115], variation: [51, 36, 40], highlight: [23, 19, 23] },
  bellflower: { fogColor: "#a989cf", shade: [112, 83, 159], variation: [43, 33, 49], highlight: [23, 22, 24] },
  "blue-flower": { fogColor: "#779ff0", shade: [63, 101, 181], variation: [44, 43, 48], highlight: [24, 28, 20] },
  firefly: { fogColor: "#dea655", shade: [171, 119, 44], variation: [47, 39, 32], highlight: [17, 16, 14] },
};

const emitterPositions = [0.06, 0.19, 0.32, 0.5, 0.65, 0.8, 0.96];
const repulsionRadius = 29;

export function createSmokeSimulation(context: CanvasRenderingContext2D, width: number, height: number) {
  let density = new Float32Array(width * height);
  let nextDensity = new Float32Array(width * height);
  const sourceByColumn = new Float32Array(width);
  const pixels = context.createImageData(width, height);
  const fadeByRow = Float32Array.from({ length: height }, (_, y) => 124 * Math.pow(y / height, 0.9));
  const sourceDepth = Math.max(2, Math.round(height * 0.22));

  return function step(time: number, cursor: SmokePoint | null, { shade, variation, highlight }: SmokePalette) {
    sourceByColumn.fill(0);
    for (const position of emitterPositions) {
      const center = width * position + Math.sin(time * 0.94 + position * 24) * 11;
      const spread = 7 + Math.sin(position * 11) * 3;
      const strength = 0.63 + 0.37 * Math.sin(time * 1.8 + position * 27);
      for (let x = 0; x < width; x++) {
        const distance = (x - center) / spread;
        sourceByColumn[x] += Math.exp(-distance * distance * 0.61) * strength;
      }
    }
    for (let x = 0; x < width; x++) {
      const texture = 0.7 + 0.2 * Math.sin(x * 0.34 + time * 1.6) + 0.1 * Math.sin(x * 0.78 - time * 2.6);
      sourceByColumn[x] *= texture * 0.25;
    }

    for (let y = 0; y < height; y++) {
      const sourceFade = Math.max(0, (y - height + sourceDepth) / sourceDepth);
      for (let x = 0; x < width; x++) {
        const phase = x * 0.037 + y * 0.106 - time * 1.06;
        let vx = 0.30 + 0.40 * Math.sin(phase) + 0.20 * Math.cos(x * 0.09 - y * 0.18 - time * 1.7);
        let vy = -0.49 + 0.30 * Math.cos(phase) + 0.21 * Math.sin(x * 0.13 + y * 0.22 + time * 1.4);
        let pressure = 0;
        if (cursor) {
          const dx = x - cursor.x;
          const dy = y - cursor.y;
          const distanceSquared = dx * dx + dy * dy;
          if (distanceSquared < repulsionRadius * repulsionRadius) {
            const distance = Math.sqrt(distanceSquared);
            pressure = (1 - distance / repulsionRadius) ** 2;
            const force = 4.8 * pressure / Math.max(2, distance);
            vx += dx * force;
            vy += dy * force;
          }
        }

        // Trace back through the flow and interpolate the surrounding density cells.
        const sx = Math.min(width - 1.001, Math.max(0, x - vx));
        const sy = Math.min(height - 1.001, Math.max(0, y - vy));
        const ix = Math.floor(sx);
        const iy = Math.floor(sy);
        const fx = sx - ix;
        const fy = sy - iy;
        const source = iy * width + ix;
        const upper = density[source] * (1 - fx) + density[source + 1] * fx;
        const lower = density[source + width] * (1 - fx) + density[source + width + 1] * fx;
        const carried = (upper * (1 - fy) + lower * fy) * (0.987 - pressure * 0.017);
        const value = carried + (1 - Math.min(1, carried)) * sourceByColumn[x] * sourceFade;

        const index = y * width + x;
        nextDensity[index] = value;
        const tint = 0.5 + 0.5 * Math.sin(x * 0.014 - time * 0.5 + y * 0.04);
        const brightness = Math.min(1, value * 1.9);
        const pixel = index * 4;
        pixels.data[pixel] = shade[0] + variation[0] * tint + highlight[0] * brightness;
        pixels.data[pixel + 1] = shade[1] + variation[1] * tint + highlight[1] * brightness;
        pixels.data[pixel + 2] = shade[2] + variation[2] * tint + highlight[2] * brightness;
        pixels.data[pixel + 3] = fadeByRow[y] * (1 - Math.exp(-value * 2));
      }
    }

    const previousDensity = density;
    density = nextDensity;
    nextDensity = previousDensity;
    context.putImageData(pixels, 0, 0);
  };
}
