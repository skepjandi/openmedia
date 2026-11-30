// The pure half of `yarn updater`: release asset names and the desktop updater's latest.json.
// No I/O, so all of it is testable.
const PRODUCT = "OpenMedia";

// Windows and Linux only: iOS, Android and macOS builds ship through their stores and are never
// published as releases (AGENTS.md, "Platforms and Pricing").
const TRIPLES = {
  "x86_64-pc-windows-msvc": "windows-x86_64",
  "aarch64-pc-windows-msvc": "windows-aarch64",
  "x86_64-unknown-linux-gnu": "linux-x86_64",
  "aarch64-unknown-linux-gnu": "linux-aarch64",
};

/** The updater's platform key for a Rust target triple. */
export function platformKey(triple) {
  const key = TRIPLES[triple];
  if (!key) throw new Error(`no desktop updater platform for target ${triple}`);
  return key;
}

/** The file the updater downloads for each OS, as `tauri build` names it. */
export const UPDATER_ARTIFACT = {
  windows: /-setup\.exe$/,
  linux: /\.AppImage$/,
};

/** The extra installer published beside the Linux updater artifact (not part of `latest.json`). */
export const LINUX_PACKAGE = /\.deb$/;

export const releaseAssetName = (version, key, extension) =>
  `${PRODUCT}_${version}_${key}.${extension}`;

const ASSET = new RegExp(
  `^${PRODUCT}_(.+?)_((?:windows|linux)-(?:aarch64|x86_64))\\.(exe|AppImage)$`,
);

/**
 * Tauri's `latest.json`: one entry per platform that has both an installer and its signature among
 * the release's assets (`.deb` packages and anything else are ignored). `signatures` maps an asset name to the text of its `.sig` file.
 */
export function buildLatestJson({ version, notes, pubDate, downloadBase, assetNames, signatures }) {
  const platforms = {};
  for (const name of assetNames) {
    const match = name.match(ASSET);
    const signature = signatures.get(`${name}.sig`);
    if (!match || match[1] !== version || signature === undefined) continue;
    platforms[match[2]] = { signature: signature.trim(), url: `${downloadBase}/${name}` };
  }
  return { version, notes, pub_date: pubDate, platforms };
}
