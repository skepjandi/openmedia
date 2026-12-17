/** Ticks or unticks `id`. A tick past the limit changes nothing. */
export function toggleSelection<T extends string>(
  selected: readonly T[],
  id: T,
  limit: number,
): T[] {
  if (selected.includes(id)) return selected.filter((existing) => existing !== id);
  return selected.length < limit ? [...selected, id] : [...selected];
}
