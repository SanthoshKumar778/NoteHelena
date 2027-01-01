const colors = [
  ["#eea064", "#c85e36", "#87342b"],
  ["#ed9870", "#b95337", "#84302a"],
  ["#eeb07b", "#cc7047", "#963e2a"],
  ["#e49360", "#b95032", "#812f29"],
];

export function createMapleLeaves(context: CanvasRenderingContext2D) {
  const shape = new Path2D("M0-11 1.65-7.3 3.25-8.55 3.4-4.55 5.7-5.3 6.65-8 7.55-5.5 10.95-5.85 9.65-3.45 11.35-2.9 8.8-.55 9.85.75 5.45 2.65 5.95 4.25 1 3.95 .65 6.2-.55 6.2-.65 4.1-5.8 4.35-5.25 2.75-9.7.85-8.6-.5-11.05-2.85-9.55-3.4-10.7-5.7-7.4-5.45-6.55-7.85-5.55-5.25-3.4-4.6-3.1-8.3-1.6-7.25Z");
  const veins = new Path2D("M0 8.6Q.4 4.4 0-7.35M0 3.6Q3.1 1.05 8.1-3.6M0 3.6Q-3.1 1.1-8-3.55M0 1.9 2.15-3.4M0 1.9-2.15-3.4");
  const palettes = colors.map((stops) => {
    const gradient = context.createLinearGradient(-5, -8, 7, 5);
    stops.forEach((color, index) => gradient.addColorStop(index / 2, color));
    return gradient;
  });
  const leaves = Array.from({ length: 17 }, (_, index) => ({
    startX: (index + Math.random()) / 17,
    startY: Math.random(),
    speed: 66 + 49 * Math.random(),
    size: 0.825 + 0.60 * Math.random(),
    phase: Math.random() * Math.PI * 2,
    drift: 19 + 37 * Math.random(),
    tilt: Math.random() * Math.PI * 2,
    palette: palettes[index % palettes.length],
  }));

  return function draw(time: number, width: number, height: number, top: number) {
    const fall = height - top + 52;
    const horizontalRange = width + 90;
    if (width <= 0 || fall <= 52) return;

    context.setTransform(context.canvas.width / width, 0, 0, context.canvas.height / height, 0, 0);
    context.clearRect(0, 0, width, height);
    for (const leaf of leaves) {
      const y = (leaf.startY * fall + leaf.speed * time) % fall - 17;
      const x = (leaf.startX * horizontalRange + time * 9) % horizontalRange - 45
        + leaf.drift * Math.sin(1.14 * time + leaf.phase);
      const fade = Math.min(1, y / 30, (fall - 26 - y) / 42);
      if (fade <= 0) continue;

      context.save();
      context.globalAlpha = fade * (0.68 + leaf.size * 0.20);
      context.translate(x, top + y);
      context.rotate(leaf.tilt + 0.72 * Math.sin(time * 1.78 + leaf.phase) + time * 0.16);
      const turn = 0.69 + 0.31 * Math.cos(time * 2.05 + leaf.phase) ** 2;
      context.scale(leaf.size * turn, leaf.size);
      context.fillStyle = leaf.palette;
      context.fill(shape);
      context.strokeStyle = "#fac180a3";
      context.lineWidth = 0.78;
      context.lineCap = "round";
      context.stroke(veins);
      context.restore();
    }
  };
}
