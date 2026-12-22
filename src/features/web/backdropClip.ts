import type { Rect } from "../../shared/ipc";

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const round = (value: number) => Math.round(value * 100) / 100;

/** Replaces boxes that overlap by the box round both, until none do: an even-odd path would show the overlap. */
function mergeOverlapping(boxes: Box[]): Box[] {
  const merged = [...boxes];
  for (let a = 0; a < merged.length; a++) {
    for (let b = a + 1; b < merged.length; b++) {
      const one = merged[a];
      const other = merged[b];
      if (
        one.left < other.right &&
        other.left < one.right &&
        one.top < other.bottom &&
        other.top < one.bottom
      ) {
        merged[a] = {
          left: Math.min(one.left, other.left),
          top: Math.min(one.top, other.top),
          right: Math.max(one.right, other.right),
          bottom: Math.max(one.bottom, other.bottom),
        };
        merged.splice(b, 1);
        return mergeOverlapping(merged);
      }
    }
  }
  return merged;
}

/**
 * The `clip-path` that keeps a page's picture out of the places where the page in front has a hole
 * for one of the shell's controls, or `undefined` where no control lies on the page.
 *
 * While a page is in front it covers its picture except through the holes, and there the picture
 * (the page as it was when the button was pressed, or as the last page was) showed through as a
 * ring of the old colours round the floating button and a stale tint in its glass. The picture is
 * still drawn and decoded, only clipped, so it is there the moment an overlay hides the page.
 *
 * Where a hole is round, the corners of its box lie under the page, so a box is enough.
 */
export function backdropClip(shot: Rect, regions: readonly Rect[]): string | undefined {
  const holes = regions
    .filter(
      (hole) =>
        hole.x < shot.x + shot.width &&
        hole.x + hole.width > shot.x &&
        hole.y < shot.y + shot.height &&
        hole.y + hole.height > shot.y,
    )
    .map((hole) => ({
      left: Math.max(hole.x, shot.x) - shot.x,
      top: Math.max(hole.y, shot.y) - shot.y,
      right: Math.min(hole.x + hole.width, shot.x + shot.width) - shot.x,
      bottom: Math.min(hole.y + hole.height, shot.y + shot.height) - shot.y,
    }));
  if (holes.length === 0) return undefined;
  const cuts = mergeOverlapping(holes).map(
    ({ left, top, right, bottom }) =>
      `M${round(left)} ${round(top)}H${round(right)}V${round(bottom)}H${round(left)}Z`,
  );
  return `path(evenodd, "M0 0H${shot.width}V${shot.height}H0Z${cuts.join("")}")`;
}
