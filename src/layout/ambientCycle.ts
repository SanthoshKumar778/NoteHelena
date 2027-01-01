const minute = 60_000;
const cycleLength = 4 * minute;

export function ambientMixAt(elapsed: number) {
  const time = elapsed % cycleLength;
  const leaves = time < 2 * minute
    ? Math.max(0, (time - minute) / minute)
    : Math.min(1, (cycleLength - time) / minute);
  return { smoke: 1 - leaves, leaves };
}
