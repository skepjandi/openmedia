import { create } from "zustand";
import type { Rect } from "../shared/ipc";

interface MeasuredRegionsState {
  /** The shell's interactive regions as last measured, the same rectangles native code is sent. */
  regions: readonly Rect[];
  set: (regions: readonly Rect[]) => void;
}

/** For the parts of the shell that follow the controls' places: the pictures of the pages. */
export const useMeasuredRegions = create<MeasuredRegionsState>((set, get) => ({
  regions: [],
  set: (regions) => {
    const known = get().regions;
    const same =
      known.length === regions.length &&
      known.every(
        (region, index) =>
          region.x === regions[index].x &&
          region.y === regions[index].y &&
          region.width === regions[index].width &&
          region.height === regions[index].height,
      );
    if (!same) set({ regions });
  },
}));
