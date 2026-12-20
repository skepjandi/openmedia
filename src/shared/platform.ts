/** True in the Android WebView. The shell uses it for Android-only system input and styling. */
export const isAndroid = (): boolean => /Android/i.test(navigator.userAgent);

/** True on iPhone and iPad, including iPadOS reporting a Mac user agent with a touch screen. */
export const isIos = (): boolean =>
  /iPhone|iPad|iPod/i.test(navigator.userAgent) ||
  (/Macintosh/i.test(navigator.userAgent) && navigator.maxTouchPoints > 1);

/**
 * True on Windows and Linux, which have no store: every feature is unlocked there and Rust
 * reports Pro from the first call. Case-sensitive so a test environment's lowercase "linux" does
 * not match; Android's user agent also says "Linux".
 */
export const isStorelessDesktop = (userAgent: string = navigator.userAgent): boolean =>
  /Windows NT|Linux/.test(userAgent) && !/Android/i.test(userAgent);

/** True on Linux desktop, where the owner check is still blocked by #677, so the favorite lock is not offered. */
export const isLinux = (userAgent: string = navigator.userAgent): boolean =>
  /Linux/.test(userAgent) && !/Android/i.test(userAgent);

/** True on Windows desktop, where the floating button's page hole must fit its shadow. */
export const isWindows = (userAgent: string = navigator.userAgent): boolean =>
  /Windows NT/.test(userAgent);

/** True where the shell's bundled PDF.js viewer is used for local downloads. */
export const supportsPdfViewer = (userAgent: string = navigator.userAgent): boolean =>
  /Android/i.test(userAgent) || isLinux(userAgent);

/** True on a Mac, where the command key is Cmd and Control is a separate modifier. */
export const isMac = (userAgent: string = navigator.userAgent): boolean =>
  /Macintosh/.test(userAgent) && !/iPhone|iPad|iPod/.test(userAgent);

/**
 * The name of the OS store that keeps the assistant's API keys, for the words that say where a
 * key is. Rust picks the store per target (`secrets.rs`); this mirrors it.
 */
export const secretStoreName = (userAgent: string = navigator.userAgent): string => {
  if (/Android/i.test(userAgent)) return "Android Keystore";
  if (isIos()) return "iOS Keychain";
  if (isMac(userAgent)) return "macOS Keychain";
  if (/Windows NT/.test(userAgent)) return "Credential Manager";
  return "Secret Service";
};
