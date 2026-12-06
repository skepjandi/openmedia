export function insertAtSelection(
  text: string,
  selectionStart: number,
  selectionEnd: number,
  inserted: string,
): { text: string; cursor: number } {
  const start = Math.max(0, Math.min(text.length, selectionStart));
  const end = Math.max(start, Math.min(text.length, selectionEnd));
  return {
    text: text.slice(0, start) + inserted + text.slice(end),
    cursor: start + inserted.length,
  };
}

export function formatDashboardError(error: string): string {
  const reason = error.replace(/^collector:\s*/i, "").replace(/^invalid dashboard:\s*/i, "");
  return `Dashboard could not be previewed: ${reason}`;
}
