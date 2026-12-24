/**
 * What the prompt says about a file a page wants to download: the last part of its address and the
 * host it comes from. The site chose the name, so characters that are not shown are dropped: one
 * that turns the writing direction makes `photo-\u202Egpj.exe` read as `photo-exe.jpg`.
 */
export function downloadSource(address: string): { name: string; host: string } {
  const url = new URL(address);
  const last = url.pathname.split("/").filter(Boolean).pop() ?? "";
  let name = last;
  try {
    name = decodeURIComponent(last);
  } catch {
    // Not valid percent-encoding: shown as it is written.
  }
  return { name: name.replace(/[\p{Cc}\p{Cf}]/gu, "").trim(), host: url.host };
}

export async function startPageDownloadAfterConfirmation(
  confirm: () => Promise<boolean>,
  startDownload: () => Promise<unknown>,
): Promise<void> {
  if (await confirm()) await startDownload();
}
