import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import { ambientMixAt, ambientScheduleAt } from "../src/layout/ambientCycle.ts";

test("smoke and the falling effect hold and crossfade on a four-minute loop", () => {
  for (const [second, falling] of [
    [0, 0], [59, 0], [60, 0], [75, 0.25], [90, 0.5], [105, 0.75], [120, 1],
    [150, 1], [180, 1], [195, 0.75], [210, 0.5], [225, 0.25], [240, 0], [330, 0.5],
  ]) {
    assert.deepEqual(ambientMixAt(second * 1000), { smoke: 1 - falling, falling }, `at ${second}s`);
  }
});

test("the hourly effect schedule repeats from 01:00 IST and crosses midnight on the UTC half hour", () => {
  const start = Date.parse("2026-12-31T19:30:00Z"); // January 1, 01:00 IST.
  const hour = 3_600_000;
  const sequence = ["maple", "snow", "cherry", "bellflower", "blue-flower", "firefly"];
  assert.equal(ambientScheduleAt(start - 1).effect, "firefly");
  for (let slot = 0; slot <= 24; slot++) {
    const time = start + slot * hour;
    const effect = sequence[slot % sequence.length];
    assert.deepEqual(ambientScheduleAt(time), { effect, smoke: 1, falling: 0 });
    assert.deepEqual(ambientScheduleAt(time + 120_000), { effect, smoke: 0, falling: 1 });
    assert.deepEqual(ambientScheduleAt(time + 240_000), { effect, smoke: 1, falling: 0 });
    const finalFrame = ambientScheduleAt(time + hour - 1);
    assert.equal(finalFrame.effect, effect);
    assert.ok(finalFrame.falling < 0.001);
  }
});

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const json = (path) => JSON.parse(read(path));

test("the renderer capability grants exactly the registered workspace commands", () => {
  const config = json("src-tauri/tauri.conf.json");
  const capability = json("src-tauri/capabilities/main.json");
  const build = read("src-tauri/build.rs").split(".commands(&[")[1].split("])")[0];
  const native = read("src-tauri/src/main.rs").split("tauri::generate_handler![")[1].split("]")[0];
  const advertised = [...build.matchAll(/"([a-z_]+)"/g)].map(([, name]) => name);
  const registered = native.split(",").map((name) => name.trim()).filter(Boolean);
  assert.deepEqual(advertised.toSorted(), registered.toSorted());
  assert.deepEqual(config.app.security.capabilities, [capability.identifier]);
  assert.deepEqual(capability.windows, ["main"]);
  assert.equal(capability.remote, undefined);
  assert.deepEqual(capability.permissions.toSorted(), [
    ...advertised.map((name) => `allow-${name.replaceAll("_", "-")}`),
    "core:event:allow-listen",
    "core:event:allow-unlisten",
    "core:window:allow-close",
    "core:window:allow-internal-toggle-maximize",
    "core:window:allow-is-maximized",
    "core:window:allow-minimize",
    "core:window:allow-start-dragging",
    "core:window:allow-toggle-maximize",
  ].toSorted());
});

test("production web content, navigation and Windows package defaults stay scoped", () => {
  const config = json("src-tauri/tauri.conf.json");
  const windows = json("src-tauri/tauri.windows.conf.json").bundle;
  const { csp } = config.app.security;
  assert.equal(config.app.withGlobalTauri, false);
  assert.doesNotMatch(csp, /unsafe-inline|unsafe-eval|ws:/);
  for (const directive of ["frame-src", "frame-ancestors", "form-action", "base-uri", "object-src"]) {
    assert.ok(csp.includes(`${directive} 'none'`), directive);
  }
  assert.equal(config.app.windows[0].create, false);
  assert.equal(config.app.windows[0].dragDropEnabled, false);
  assert.equal(config.app.windows[0].decorations, false);
  assert.equal(config.app.windows[0].maximized, true);
  assert.deepEqual(windows.targets, ["nsis"]);
  assert.equal(windows.windows.nsis.installMode, "currentUser");
  assert.equal(windows.windows.allowDowngrades, false);
  assert.equal(config.bundle.windows.webviewInstallMode.type, "offlineInstaller");
  assert.match(read(`src-tauri/${windows.windows.nsis.installerHooks}`), /StrCpy \$DeleteAppDataCheckboxState 0/);
  assert.equal(config.version, json("package.json").version);
  assert.match(read("src-tauri/Cargo.toml"), new RegExp(`version = "${config.version.replaceAll(".", "\\.")}"`));
});

function luminance(hex) {
  const rgb = hex.match(/[\da-f]{2}/gi).map((channel) => parseInt(channel, 16) / 255)
    .map((channel) => channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4);
  return rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722;
}

test("core text and focus tokens meet WCAG contrast on both palettes", () => {
  const css = read("src/styles.css");
  const light = css.match(/:root\s*\{([^}]+)\}/)[1];
  const dark = css.match(/:root\[data-theme="dark"\]\s*\{([^}]+)\}/)[1];
  for (const palette of [light, dark]) {
    const colors = Object.fromEntries([...palette.matchAll(/--([\w-]+): (#\p{ASCII_Hex_Digit}{6});/gu)]
      .map(([, name, hex]) => [name, luminance(hex)]));
    for (const [fg, bg, required] of [
      ["ink", "canvas", 4.5], ["ink", "raised", 4.5], ["muted", "surface", 4.5],
      ["muted", "canvas", 4.5], ["accent", "surface", 4.5], ["on-accent", "accent", 4.5],
      ["chrome-muted", "chrome", 4.5], ["error", "error-wash", 4.5], ["focus", "surface", 3],
      ["focus", "canvas", 3], ["chrome-focus", "chrome", 3], ["muted", "raised", 4.5],
      ...Array.from({ length: 7 }, (_, index) => ["surface", "raised", "canvas"].map(
        (background) => [`chart-${index + 1}`, background, 3],
      )).flat(),
    ]) {
      const ratio = (Math.max(colors[fg], colors[bg]) + 0.05) / (Math.min(colors[fg], colors[bg]) + 0.05);
      assert.ok(ratio >= required, `${fg} against ${bg}: ${ratio.toFixed(2)}`);
    }
  }
});

test("the shipped logical schema documentation matches the numbered migrations", () => {
  const storage = read("src-tauri/src/storage.rs");
  const migrations = [...storage.matchAll(/include_str!\("..\/migrations\/([^"]+)"\)/g)]
    .map(([, filename]) => filename);
  assert.ok(migrations.length > 0);
  const database = new DatabaseSync(":memory:");
  try {
    for (const migration of migrations) database.exec(read(`src-tauri/migrations/${migration}`));
    const shipped = database.prepare("PRAGMA table_list").all()
      .filter(({ schema, name, type }) => schema === "main" && !name.startsWith("sqlite_") &&
        (type === "table" || type === "virtual"))
      .map(({ name }) => name).sort();
    const doc = read("database-design.md").split("## Shipped logical schema")[1].split("\n## ")[0];
    const documented = [...doc.matchAll(/^\| ([a-z][a-z_]+) \|/gm)].map(([, name]) => name).sort();
    assert.deepEqual(documented, shipped);
  } finally {
    database.close();
  }
});
