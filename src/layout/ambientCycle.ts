const minute = 60_000;
const hour = 60 * minute;
const cycleLength = 4 * minute;
const indiaOffset = 330 * minute;
const effectOrder = ["maple", "snow", "cherry", "bellflower", "blue-flower", "firefly"] as const;

export type AmbientEffect = (typeof effectOrder)[number];

export function ambientMixAt(elapsed: number) {
  const time = elapsed % cycleLength;
  const falling = time < 2 * minute
    ? Math.max(0, (time - minute) / minute)
    : Math.min(1, (cycleLength - time) / minute);
  return { smoke: 1 - falling, falling };
}

export function ambientScheduleAt(timestamp: number) {
  const indiaTime = timestamp + indiaOffset;
  const elapsedHours = Math.floor(indiaTime / hour);
  // The sequence begins at 01:00 IST. Each six-hour block repeats in the same order.
  const effectIndex = ((elapsedHours - 1) % effectOrder.length + effectOrder.length) % effectOrder.length;
  return {
    effect: effectOrder[effectIndex],
    ...ambientMixAt(indiaTime - elapsedHours * hour),
  };
}
