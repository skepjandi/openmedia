#!/usr/bin/env node
/**
 * Renders the alternate app icons a Pro user can pick (`assets/app-icons.json`) from the same
 * artwork as the default icon (`assets/icon-source.svg`), and writes them where each platform
 * reads them. The output is committed; run this only when the palette or the artwork changes.
 *
 *   iOS      src-tauri/gen/apple/Assets.xcassets/AppIcon-<id>.appiconset (one 1024 px image)
 *   Android  src-tauri/gen/android/app/src/main/res: an adaptive icon per id (foreground per
 *            density, background colour) plus a plain icon for Android 7.x, which has no adaptive icons
 *   Shell    src/assets/app-icons/<id>.png, the preview in Settings (`default.png` is the shipped icon)
 *
 * Rendering needs `rsvg-convert` (librsvg) and `magick` (ImageMagick) on the PATH.
 */
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const icons = JSON.parse(readFileSync(path.join(root, "assets/app-icons.json"), "utf8"));
const source = readFileSync(path.join(root, "assets/icon-source.svg"), "utf8");

const IOS_DIR = path.join(root, "src-tauri/gen/apple/Assets.xcassets");
const ANDROID_RES = path.join(root, "src-tauri/gen/android/app/src/main/res");
const PREVIEW_DIR = path.join(root, "src/assets/app-icons");

/** The artwork's three tones in the source file, darkest first. */
const SOURCE_TONES = ["rgb(7,18,56)", "rgb(24,45,94)", "rgb(64,96,183)"];

/** Pixels per density: the adaptive foreground is 108 dp, the plain icon 48 dp. */
const DENSITIES = { mdpi: 1, hdpi: 1.5, xhdpi: 2, xxhdpi: 3, xxxhdpi: 4 };

/** The artwork on the 1024 canvas of the source: 86 % scale. */
const ARTWORK = /<g transform="[^"]*">/;

function recolor(svg, icon) {
  let out = svg.replace(/<rect [^>]*\/>/, "");
  SOURCE_TONES.forEach((tone, index) => {
    out = out.replaceAll(`fill="${tone}"`, `fill="${icon.art[index]}"`);
  });
  return out;
}

function withScale(svg, scale) {
  return svg.replace(
    ARTWORK,
    `<g transform="translate(512 512) scale(${scale}) translate(-1028.096 -1032.192)">`,
  );
}

function tile(icon, scale, rounded) {
  const art = withScale(recolor(source, icon), scale);
  const rect = `<rect width="1024" height="1024" rx="${rounded ? 190 : 0}" fill="${icon.background}"/>`;
  return art.replace(ARTWORK, (open) => `${rect}${open}`);
}

function foreground(icon) {
  return withScale(recolor(source, icon), 0.51);
}

function render(svg, size, target) {
  const temp = path.join(tmpdir(), `om-icon-${process.pid}.svg`);
  writeFileSync(temp, svg);
  mkdirSync(path.dirname(target), { recursive: true });
  execFileSync("rsvg-convert", ["-w", String(size), "-h", String(size), temp, "-o", target]);
  rmSync(temp);
}

function writeIos(icon) {
  const dir = path.join(IOS_DIR, `AppIcon-${icon.id}.appiconset`);
  render(tile(icon, 0.86, false), 1024, path.join(dir, "icon.png"));
  // The App Store refuses an icon with an alpha channel.
  execFileSync("magick", [
    path.join(dir, "icon.png"),
    "-background",
    icon.background,
    "-alpha",
    "remove",
    "-alpha",
    "off",
    path.join(dir, "icon.png"),
  ]);
  const contents = {
    images: [{ filename: "icon.png", idiom: "universal", platform: "ios", size: "1024x1024" }],
    info: { author: "xcode", version: 1 },
  };
  writeFileSync(path.join(dir, "Contents.json"), `${JSON.stringify(contents, null, 2)}\n`);
}

function writeAndroid(icon) {
  for (const [density, factor] of Object.entries(DENSITIES)) {
    const dir = path.join(ANDROID_RES, `mipmap-${density}`);
    render(foreground(icon), 108 * factor, path.join(dir, `ic_launcher_${icon.id}_foreground.png`));
    render(tile(icon, 0.62, true), 48 * factor, path.join(dir, `ic_launcher_${icon.id}.png`));
  }
  writeFileSync(
    path.join(ANDROID_RES, "mipmap-anydpi-v26", `ic_launcher_${icon.id}.xml`),
    `<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <foreground android:drawable="@mipmap/ic_launcher_${icon.id}_foreground"/>
  <background android:drawable="@color/ic_launcher_${icon.id}_background"/>
</adaptive-icon>
`,
  );
}

function writeAndroidColors() {
  const colors = icons
    .map(
      (icon) =>
        `  <color name="ic_launcher_${icon.id}_background">${icon.background.toUpperCase()}</color>`,
    )
    .join("\n");
  writeFileSync(
    path.join(ANDROID_RES, "values", "ic_launcher_alternates.xml"),
    `<?xml version="1.0" encoding="utf-8"?>
<resources>
${colors}
</resources>
`,
  );
}

mkdirSync(path.join(ANDROID_RES, "mipmap-anydpi-v26"), { recursive: true });
for (const icon of icons) {
  writeIos(icon);
  writeAndroid(icon);
  render(tile(icon, 0.86, false), 256, path.join(PREVIEW_DIR, `${icon.id}.png`));
}
writeAndroidColors();
render(
  tile({ background: "#ffffff", art: SOURCE_TONES }, 0.86, false),
  256,
  path.join(PREVIEW_DIR, "default.png"),
);
console.log(`Rendered ${icons.length} app icons.`);
