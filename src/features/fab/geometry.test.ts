import { describe, expect, it } from "vitest";
import {
  DIAL_RADIUS,
  RING_HALF_SPAN,
  FAB_SIZE,
  FAVORITE_SIZE,
  HOLD_SCALE,
  SETTINGS_SIZE,
  clampDragPosition,
  clampRotation,
  dialMaxRotation,
  dialSlots,
  dialTargetAt,
  dialTurn,
  dialWindow,
  fabCenter,
  HIDE_REACH,
  PEEK_HEIGHT,
  peekCenterY,
  pushedOffEdge,
  separateVerticalPosition,
  snapRotation,
  snapToEdge,
  snapToolScroll,
  toolArrows,
  toolLine,
  toolScrollRange,
  toolPlan,
  toolSlots,
  type ToolItem,
  type DialItem,
  type Insets,
  type Size,
} from "./geometry";

const phone = { width: 393, height: 852 };
const insets: Insets = { top: 59, bottom: 34, left: 0, right: 0 };

describe("snapToEdge", () => {
  it("picks the nearer edge", () => {
    expect(snapToEdge({ x: 100, y: 400 }, phone, insets).edge).toBe("left");
    expect(snapToEdge({ x: 300, y: 400 }, phone, insets).edge).toBe("right");
  });

  it("keeps the button inside the safe area", () => {
    const top = snapToEdge({ x: 10, y: -500 }, phone, insets);
    const bottom = snapToEdge({ x: 10, y: 5000 }, phone, insets);
    expect(fabCenter("left", top.y, phone, insets).y - FAB_SIZE / 2).toBeGreaterThanOrEqual(
      insets.top,
    );
    expect(fabCenter("left", bottom.y, phone, insets).y + FAB_SIZE / 2).toBeLessThanOrEqual(
      phone.height - insets.bottom,
    );
  });
});

describe("separateVerticalPosition", () => {
  it("rests clear of the camera at either side of a phone held sideways", () => {
    const sideways = { width: 874, height: 402 };
    const camera: Insets = { top: 0, bottom: 20, left: 62, right: 62 };
    const half = FAB_SIZE / 2;
    expect(fabCenter("left", 200, sideways, camera).x - half).toBeGreaterThanOrEqual(62);
    expect(fabCenter("right", 200, sideways, camera).x + half).toBeLessThanOrEqual(874 - 62);
  });

  it("moves to the nearest safe position without crossing the viewport bounds", () => {
    expect(separateVerticalPosition(150, 150, 50, 250, 74)).toBe(76);
    expect(separateVerticalPosition(80, 100, 50, 250, 74)).toBe(174);
    expect(separateVerticalPosition(240, 230, 50, 250, 74)).toBe(156);
  });

  it("leaves positions outside the clearance unchanged", () => {
    expect(separateVerticalPosition(100, 180, 50, 250, 74)).toBe(100);
  });
});

const tool = (kind: "settings" | "history" | "tabs"): DialItem => ({
  target: { kind },
  size: SETTINGS_SIZE,
  section: 0,
});
const favorite = (index: number, section: number): DialItem => ({
  target: { kind: "favorite", index },
  size: FAVORITE_SIZE,
  section,
});
const items: DialItem[] = [
  tool("settings"),
  tool("history"),
  tool("tabs"),
  favorite(0, 1),
  favorite(1, 1),
  favorite(2, 2),
  favorite(3, 2),
  favorite(4, 2),
  favorite(5, 2),
];

describe("dialWindow", () => {
  it("is the whole ring in the middle of the screen", () => {
    const origin = fabCenter("left", 426, phone, insets);
    expect(dialWindow(origin, "left", phone, insets)).toEqual({
      lo: -RING_HALF_SPAN,
      hi: RING_HALF_SPAN,
    });
    const right = fabCenter("right", 426, phone, insets);
    expect(dialWindow(right, "right", phone, insets)).toEqual({
      lo: -RING_HALF_SPAN,
      hi: RING_HALF_SPAN,
    });
  });

  it("loses the part that would leave the screen near the top", () => {
    const origin = fabCenter("left", 0, phone, insets);
    const { lo, hi } = dialWindow(origin, "left", phone, insets);
    expect(lo).toBeGreaterThan(-90);
    expect(hi).toBe(RING_HALF_SPAN);
  });
});

describe("dialSlots", () => {
  const origin = fabCenter("left", 426, phone, insets);

  it("lists the items top to bottom on both edges, the first at the top", () => {
    for (const edge of ["left", "right"] as const) {
      const at = fabCenter(edge, 426, phone, insets);
      const slots = dialSlots(at, edge, phone, insets, items, 0);
      const ys = slots.map((slot) => slot.center.y);
      expect(ys).toEqual([...ys].sort((a, b) => a - b));
      expect(slots[0].center.y).toBeLessThan(at.y);
    }
  });

  it("opens away from the edge the button rests on", () => {
    const left = dialSlots(origin, "left", phone, insets, items, 0);
    expect(left.every((slot) => slot.center.x >= origin.x - 1e-6)).toBe(true);
    const right = fabCenter("right", 426, phone, insets);
    const mirrored = dialSlots(right, "right", phone, insets, items, 0);
    expect(mirrored.every((slot) => slot.center.x <= right.x + 1e-6)).toBe(true);
  });

  it("keeps every item the same distance from the button and clear of its neighbours", () => {
    const slots = dialSlots(origin, "left", phone, insets, items, 0);
    for (const slot of slots) {
      expect(Math.hypot(slot.center.x - origin.x, slot.center.y - origin.y)).toBeCloseTo(
        DIAL_RADIUS,
      );
    }
    const visible = slots.filter((slot) => slot.opacity === 1);
    visible.slice(1).forEach((slot, i) => {
      const gap = Math.hypot(
        slot.center.x - visible[i].center.x,
        slot.center.y - visible[i].center.y,
      );
      expect(gap).toBeGreaterThanOrEqual((slot.size + visible[i].size) / 2);
    });
  });

  it("shows only the items on the visible arc and fades the rest out", () => {
    const slots = dialSlots(origin, "left", phone, insets, items, 0);
    expect(slots.slice(0, 4).every((slot) => slot.opacity === 1)).toBe(true);
    expect(slots[items.length - 1].opacity).toBe(0);
  });

  it("brings later items into view as the dial turns", () => {
    const window = dialWindow(origin, "left", phone, insets);
    const turned = dialMaxRotation(items, window);
    const slots = dialSlots(origin, "left", phone, insets, items, turned);
    expect(slots[items.length - 1].opacity).toBe(1);
    expect(slots[0].opacity).toBe(0);
  });

  it("keeps every visible item on screen near the top and bottom edges", () => {
    for (const edge of ["left", "right"] as const) {
      for (const y of [0, 100, 426, 750, 5000]) {
        const at = fabCenter(edge, y, phone, insets);
        for (const rotation of [0, 1, 2.5]) {
          for (const slot of dialSlots(at, edge, phone, insets, items, rotation)) {
            if (slot.opacity < 1) continue;
            const half = slot.size / 2;
            expect(slot.center.x - half).toBeGreaterThanOrEqual(0);
            expect(slot.center.x + half).toBeLessThanOrEqual(phone.width);
            expect(slot.center.y - half).toBeGreaterThanOrEqual(insets.top);
            expect(slot.center.y + half).toBeLessThanOrEqual(phone.height - insets.bottom);
          }
        }
      }
    }
  });
});

describe("dial rotation", () => {
  const origin = fabCenter("left", 426, phone, insets);
  const window = dialWindow(origin, "left", phone, insets);

  it("never turns before the first item or past the last", () => {
    const max = dialMaxRotation(items, window);
    expect(max).toBeGreaterThan(0);
    expect(clampRotation(-3, items, window)).toBe(0);
    expect(clampRotation(max + 4, items, window)).toBe(max);
  });

  it("does not turn when every item already fits", () => {
    expect(dialMaxRotation(items.slice(0, 3), window)).toBe(0);
    expect(dialMaxRotation([], window)).toBe(0);
  });

  it("settles with an item on the first stop", () => {
    const settled = snapRotation(2.2, items, window);
    const slots = dialSlots(origin, "left", phone, insets, items, settled);
    const first = slots.find((slot) => slot.opacity === 1) ?? slots[0];
    const radians = (window.lo * Math.PI) / 180;
    const top = {
      x: origin.x + DIAL_RADIUS * Math.cos(radians),
      y: origin.y + DIAL_RADIUS * Math.sin(radians),
    };
    expect(Math.hypot(first.center.x - top.x, first.center.y - top.y)).toBeLessThan(1e-6);
  });

  it("follows a finger: dragging down the arc moves the items down it on either edge", () => {
    for (const edge of ["left", "right"] as const) {
      const at = fabCenter(edge, 426, phone, insets);
      const side = edge === "left" ? 1 : -1;
      const from = { x: at.x + side * DIAL_RADIUS, y: at.y };
      const to = { x: at.x + side * DIAL_RADIUS * 0.87, y: at.y + DIAL_RADIUS * 0.5 };
      const turn = dialTurn(at, edge, from, to);
      // moving down the dial means going back to earlier items
      expect(turn).toBeCloseTo(-1, 1);
      expect(dialTurn(at, edge, to, from)).toBeCloseTo(1, 1);
    }
  });
});

const tools = (count: number): ToolItem[] =>
  Array.from({ length: count }, (_, i) => ({
    target: { kind: i % 2 ? "tabs" : "stats" } as const,
    size: 44,
  }));

describe("the tool line", () => {
  const origin = fabCenter("left", 426, phone, insets);
  const plan = toolPlan(origin, phone, insets);
  const slots = (count: number, top: number, scroll: number, at = origin) =>
    toolSlots(at, phone, insets, tools(count), top, toolPlan(at, phone, insets), scroll);

  it("puts the page buttons where there is more room", () => {
    expect(toolPlan(fabCenter("left", 100, phone, insets), phone, insets).pageBelow).toBe(true);
    expect(toolPlan(fabCenter("left", 800, phone, insets), phone, insets).pageBelow).toBe(false);
  });

  it("holds Settings next to the button on the page side, before the sliding buttons", () => {
    const line = slots(7, 3, 0);
    expect(plan.pageBelow).toBe(true);
    expect(plan.settings).toBeCloseTo(origin.y - line[2].center.y);
    expect(line[3].center.y - (origin.y + plan.settings)).toBeCloseTo(52);
    const low = toolPlan(fabCenter("left", 800, phone, insets), phone, insets);
    expect(low.settings).toBeLessThan(0);
    expect(low.topStart).toBeCloseTo(-low.settings + 52);
  });

  it("runs straight up and down from the button, a step apart, and shows everything at rest", () => {
    const line = slots(7, 3, 0);
    line.forEach((slot) => {
      expect(slot.center.x).toBe(origin.x);
      expect(slot.opacity).toBe(1);
    });
    expect(line[2].center.y).toBeCloseTo(origin.y - plan.topStart);
    expect(line[3].center.y).toBeCloseTo(origin.y + plan.bottomStart);
    line.slice(1).forEach((slot, i) => {
      if (i !== 2) expect(slot.center.y - line[i].center.y).toBeCloseTo(52);
    });
  });

  it("slides the list along the line, a step at a time", () => {
    const rest = slots(7, 3, 0);
    const slid = slots(7, 3, 1);
    // Every button moves a step down, but the one that reached the open button's room.
    slid.forEach((slot, i) => {
      if (i !== 2) expect(slot.center.y - rest[i].center.y).toBeCloseTo(52);
    });
  });

  it("jumps a button that slides up to the open button to its other side, never fading it", () => {
    const before = slots(7, 3, 0.9)[2];
    expect(before.center.y).toBeLessThan(origin.y);
    const after = slots(7, 3, 1)[2];
    expect(after.center.y).toBeCloseTo(origin.y + plan.bottomStart);
    for (const scroll of [0.25, 0.5, 0.75, 1, 1.5, 2]) {
      expect(slots(7, 3, scroll)[2].opacity).toBe(1);
    }
  });

  it("is one run with no empty patch once the whole list is on one side", () => {
    const line = slots(7, 3, 3).filter((slot) => slot.opacity === 1);
    expect(line.length).toBeGreaterThan(3);
    expect(line[0].center.y).toBeCloseTo(origin.y + plan.bottomStart);
    line.slice(1).forEach((slot, i) => {
      expect(slot.center.y - line[i].center.y).toBeCloseTo(52);
    });
  });

  it("fades buttons out near the top and bottom of the screen", () => {
    const range = toolScrollRange(origin, phone, insets, 7, 3, plan);
    const line = slots(7, 3, range.max);
    expect(line[0].center.y).toBeGreaterThan(origin.y);
    expect(line.some((slot) => slot.opacity === 0)).toBe(true);
    const bottom = slots(7, 3, 0, fabCenter("left", 700, phone, insets));
    expect(
      bottom.every((slot) => slot.center.y + slot.size / 2 <= phone.height - insets.bottom + 31),
    ).toBe(true);
    expect(bottom.some((slot) => slot.opacity < 1)).toBe(true);
  });

  it("slides as far as the last button reaching the top and the first the bottom", () => {
    const range = toolScrollRange(origin, phone, insets, 7, 3, plan);
    expect(range.min).toBeLessThan(0);
    expect(range.max).toBeGreaterThan(0);
    expect(toolScrollRange(origin, phone, insets, 0, 0, plan)).toEqual({ min: 0, max: 0 });
    expect(snapToolScroll(2.4, range)).toBe(2);
    expect(snapToolScroll(999, range)).toBe(range.max);
    expect(snapToolScroll(-999, range)).toBe(range.min);
  });

  it("keeps clear of the ring", () => {
    const ring = dialSlots(origin, "left", phone, insets, items, 0).filter(
      (slot) => slot.opacity === 1,
    );
    for (const a of slots(7, 3, 0)) {
      for (const b of ring) {
        const gap = Math.hypot(a.center.x - b.center.x, a.center.y - b.center.y);
        expect(gap).toBeGreaterThanOrEqual((a.size + b.size) / 2);
      }
    }
  });
});

describe("the arrows of the tool line", () => {
  const landscape = { width: 874, height: 402 };
  const sides = { top: 0, bottom: 21, left: 62, right: 62 };
  const arrowsAt = (
    view: Size,
    safe: Insets,
    y: number,
    count: number,
    top: number,
    scroll = 0,
  ) => {
    const at = fabCenter("right", y, view, safe);
    const plan = toolPlan(at, view, safe);
    const slots = toolSlots(at, view, safe, tools(count), top, plan, scroll);
    return { at, plan, slots, arrows: toolArrows(at, view, safe, slots, plan) };
  };

  it("has none while every button is on screen", () => {
    expect(arrowsAt(phone, insets, 426, 5, 2).arrows).toEqual([]);
  });

  it("keeps Settings on a sideways phone wherever the button rests", () => {
    for (const y of [0, 100, 190, 280, 402]) {
      const { at, plan } = arrowsAt(landscape, sides, y, 11, 6);
      expect(at.y + plan.settings).toBeGreaterThanOrEqual(22);
      expect(at.y + plan.settings).toBeLessThanOrEqual(402 - 21 - 22);
    }
  });

  it("points to the end that holds hidden buttons and brings them back when pressed", () => {
    const rest = arrowsAt(phone, insets, 426, 20, 10);
    expect(rest.arrows.map((arrow) => arrow.side)).toEqual(["up", "down"]);
    for (const arrow of rest.arrows) {
      expect(arrow.center.y).toBeGreaterThan(0);
      expect(arrow.center.y).toBeLessThan(phone.height - insets.bottom);
      const slid = arrowsAt(phone, insets, 426, 20, 10, arrow.step).slots;
      expect(slid.some((slot, i) => slot.opacity === 1 && rest.slots[i].opacity < 1)).toBe(true);
    }
  });

  it("puts the arrow of an end with no room beside the one at the other end", () => {
    const { arrows, at } = arrowsAt(landscape, sides, 402, 11, 6);
    const [up, down] = arrows;
    expect([up.side, down.side]).toEqual(["up", "down"]);
    expect(down.center.y).toBe(up.center.y);
    // The button is on the right: the second arrow goes toward the middle of the screen.
    expect(down.center.x).toBeLessThan(at.x - 40);
    const slid = arrowsAt(landscape, sides, 402, 11, 6, down.step);
    expect(slid.arrows.map((arrow) => arrow.side)).toContain("up");
  });
});

describe("the collectors button on the tool line", () => {
  const groups = {
    collectors: ["collectors"],
    switches: ["incognito", "controls", "dark", "tech", "downloads"],
    page: ["stats", "tabs", "history", "profiles", "settings"],
  };
  const lineAt = (y: number, scroll = 0) => {
    const at = fabCenter("left", y, phone, insets);
    const plan = toolPlan(at, phone, insets);
    const { above, below } = toolLine(plan, groups);
    const items: ToolItem[] = [...above, ...below].map((name) => ({
      target: { kind: name } as unknown as ToolItem["target"],
      size: 44,
    }));
    const slots = toolSlots(at, phone, insets, items, above.length, plan, scroll);
    return { plan, above, below, slots, order: [...above, ...below] };
  };

  it("leads the whole line where the page buttons run above the button", () => {
    const { plan, order } = lineAt(700);
    expect(plan.pageBelow).toBe(false);
    expect(order[0]).toBe("collectors");
  });

  it("stays on screen at rest wherever the button is in the upper half with room above", () => {
    [200, 300, 426].forEach((y) => {
      const { plan, above, order, slots } = lineAt(y);
      expect(plan.pageBelow).toBe(true);
      expect(above.at(-1)).toBe("collectors");
      expect(slots[order.indexOf("collectors")].opacity).toBeGreaterThan(0);
    });
  });

  it("is visible at rest on the lower half with the full switch list", () => {
    [500, 600, 700].forEach((y) => {
      const { order, slots } = lineAt(y);
      expect(slots[order.indexOf("collectors")].opacity).toBeGreaterThan(0);
    });
  });
});

describe("dialTargetAt", () => {
  const origin = fabCenter("left", 426, phone, insets);
  const slots = dialSlots(origin, "left", phone, insets, items, 0);

  it("finds the item under the finger", () => {
    expect(dialTargetAt(slots[1].center, slots)).toEqual({ kind: "history" });
    const slack = { x: slots[3].center.x + FAVORITE_SIZE / 2 + 5, y: slots[3].center.y };
    expect(dialTargetAt(slack, slots)).toEqual({ kind: "favorite", index: 0 });
  });

  it("cannot find an item that has turned out of view", () => {
    expect(dialTargetAt(slots[items.length - 1].center, slots)).not.toEqual(
      items[items.length - 1].target,
    );
  });

  it("returns null away from every item", () => {
    expect(dialTargetAt({ x: 380, y: 10 }, slots)).toBeNull();
  });
});

describe("clampDragPosition", () => {
  it("keeps the button visible when dragged beyond any viewport edge", () => {
    expect(clampDragPosition({ x: -100, y: -100 }, phone)).toEqual({ x: 0, y: 0 });
    expect(clampDragPosition({ x: 600, y: 1000 }, phone)).toEqual({
      x: phone.width,
      y: phone.height,
    });
    expect(clampDragPosition({ x: 100, y: 300 }, phone)).toEqual({ x: 100, y: 300 });
  });
});

describe("pushedOffEdge", () => {
  it("hides the button only when it is dropped at a screen edge", () => {
    expect(pushedOffEdge({ x: HIDE_REACH, y: 300 }, phone)).toBe("left");
    expect(pushedOffEdge({ x: -20, y: 300 }, phone)).toBe("left");
    expect(pushedOffEdge({ x: phone.width - HIDE_REACH, y: 300 }, phone)).toBe("right");
    expect(pushedOffEdge({ x: HIDE_REACH + 1, y: 300 }, phone)).toBeNull();
    expect(pushedOffEdge(fabCenter("right", 300, phone, insets), phone)).toBeNull();
  });
});

describe("peekCenterY", () => {
  it("keeps the tab clear of the status bar and the home indicator", () => {
    expect(peekCenterY(0, phone, insets)).toBeGreaterThanOrEqual(insets.top + PEEK_HEIGHT / 2);
    expect(peekCenterY(phone.height, phone, insets)).toBeLessThanOrEqual(
      phone.height - insets.bottom - PEEK_HEIGHT / 2,
    );
    expect(peekCenterY(400, phone, insets)).toBe(400);
  });

  it("rests far enough from every edge that the enlarged button, ring included, stays on screen", () => {
    const reach = (FAB_SIZE / 2) * HOLD_SCALE + 2;
    for (const edge of ["left", "right"] as const) {
      for (const y of [0, 400, 5000]) {
        const rest = fabCenter(edge, y, phone, insets);
        expect(rest.x - reach).toBeGreaterThanOrEqual(0);
        expect(rest.x + reach).toBeLessThanOrEqual(phone.width);
        expect(rest.y - reach).toBeGreaterThanOrEqual(insets.top);
        expect(rest.y + reach).toBeLessThanOrEqual(phone.height - insets.bottom);
      }
    }
  });
});
