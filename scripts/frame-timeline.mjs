#!/usr/bin/env node
// Reads a screen recording and prints what the page area showed over time, for finding white or
// black flashes and spinners (docs/wiki/slow-network-testing.md).
//
//   node scripts/frame-timeline.mjs recording.mov [--fps 30] [--page "#00a050"]
//
// Each frame's page area (the status bar and home indicator are cut off) is sorted into one class:
//   ink     the app's dark background (the splash's, the backdrop's, the empty shell's); 60% is enough
//           because the logo is drawn on it
// Time zero is the first ink frame, so the home screen before the app opens is left out.
//   paper   the app's light background
//   page    the fixture page's flat colour (scripts/slow-server.mjs)
//   white / black   an unthemed web view
//   mixed   anything else: a fade, the logo, a spinner, a real page
// `spinner` marks frames with accent-coloured pixels in the middle of the area (the splash's own
// track sits below it). The ring turns, so only some frames of a spinning ring are marked: read the
// total as "seen", not as a duration.
// Output is one line per run of equal frames. Exit code 1 when white or black ever shows.

import { spawnSync } from "node:child_process";

const args = process.argv.slice(2);
const video = args.find((arg) => !arg.startsWith("--"));
const option = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at >= 0 ? args[at + 1] : fallback;
};
if (!video) {
  console.error("usage: frame-timeline.mjs <video> [--fps 30] [--page #rrggbb]");
  process.exit(2);
}

const FPS = Number(option("fps", "30"));
const WIDTH = 96;
const HEIGHT = 208;
const rgb = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const PALETTE = {
  ink: rgb("#070b14"),
  paper: rgb("#f4f7fc"),
  page: rgb(option("page", "#00a050")),
  white: [255, 255, 255],
  black: [0, 0, 0],
};
// The spinner is a 28 px ring with a 2 px accent arc: scaled down it blends with the ink, so a
// pixel counts when it is clearly bluer than the ink and the logo's blues.
const isAccent = (r, g, b) => b > 150 && g > 100 && r < 90;
const TOLERANCE = 10;
const MAJORITY = 0.9;
// The splash and the backdrop carry the logo, so their frames are never entirely ink.
const INK_MAJORITY = 0.6;

const decoded = spawnSync(
  "ffmpeg",
  [
    "-v",
    "error",
    "-i",
    video,
    "-vf",
    `fps=${FPS},scale=${WIDTH}:${HEIGHT}:flags=area`,
    "-f",
    "rawvideo",
    "-pix_fmt",
    "rgb24",
    "-",
  ],
  { maxBuffer: 1 << 30 },
);
if (decoded.status !== 0) {
  console.error(decoded.stderr.toString());
  process.exit(2);
}

const near = (r, g, b, color) =>
  Math.abs(r - color[0]) <= TOLERANCE &&
  Math.abs(g - color[1]) <= TOLERANCE &&
  Math.abs(b - color[2]) <= TOLERANCE;

function classify(frame) {
  const top = Math.floor(HEIGHT * 0.12);
  const bottom = Math.floor(HEIGHT * 0.92);
  const counts = Object.fromEntries(Object.keys(PALETTE).map((name) => [name, 0]));
  let accent = 0;
  let total = 0;
  for (let y = top; y < bottom; y += 1) {
    for (let x = 0; x < WIDTH; x += 1) {
      const at = (y * WIDTH + x) * 3;
      const [r, g, b] = [frame[at], frame[at + 1], frame[at + 2]];
      total += 1;
      for (const [name, color] of Object.entries(PALETTE))
        if (near(r, g, b, color)) counts[name] += 1;
      const middle = x > WIDTH * 0.3 && x < WIDTH * 0.7 && y > HEIGHT * 0.35 && y < HEIGHT * 0.65;
      if (middle && isAccent(r, g, b)) accent += 1;
    }
  }
  const winner = Object.entries(counts).find(
    ([name, count]) => count / total >= (name === "ink" ? INK_MAJORITY : MAJORITY),
  );
  return { label: winner ? winner[0] : "mixed", spinner: accent >= 2 };
}

const frameSize = WIDTH * HEIGHT * 3;
const frames = Math.floor(decoded.stdout.length / frameSize);
const runs = [];
for (let index = 0; index < frames; index += 1) {
  const { label, spinner } = classify(
    decoded.stdout.subarray(index * frameSize, (index + 1) * frameSize),
  );
  const name = spinner ? `${label}+spinner` : label;
  const last = runs[runs.length - 1];
  if (last && last.name === name) last.frames += 1;
  else runs.push({ name, start: index, frames: 1 });
}

// The recording starts on the home screen: time zero is the first frame of the app's ink.
const appStart = runs.find((run) => run.name === "ink");
const origin = appStart ? appStart.start : 0;
const seconds = (frameCount) => (frameCount / FPS).toFixed(2).padStart(6);
for (const run of runs.filter((run) => run.start >= origin))
  console.log(`t=${seconds(run.start - origin)}s  ${seconds(run.frames)}s  ${run.name}`);

const total = (pattern) =>
  runs
    .filter((run) => run.start >= origin && pattern.test(run.name))
    .reduce((sum, run) => sum + run.frames, 0);
const firstPage = runs.find((run) => run.start >= origin && run.name === "page");
console.log(
  `\nframes=${frames} (${seconds(frames).trim()}s)  first page at ${firstPage ? seconds(firstPage.start - origin).trim() + "s" : "never"}  ` +
    `white=${seconds(total(/^white/)).trim()}s black=${seconds(total(/^black/)).trim()}s spinner=${seconds(total(/spinner/)).trim()}s`,
);
process.exit(total(/^(white|black)/) > 0 ? 1 : 0);
