export async function startPageDownloadAfterConfirmation(
  confirm: () => Promise<boolean>,
  startDownload: () => Promise<unknown>,
): Promise<void> {
  if (await confirm()) await startDownload();
}
