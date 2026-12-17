// @vitest-environment node

import { describe, expect, it } from "vitest";
import { encodeQr, qrPixels, qrSvg, tryEncodeQr } from "./qrCode";
import { decodeQrPixels } from "./qrReader";

const MODULE_PIXELS = 4;

const roundTrip = (text: string) => decodeQrPixels(qrPixels(encodeQr(text), MODULE_PIXELS));

describe("QR round trip", () => {
  it("reads back a link with a query string", () => {
    const link = "https://example.com/articles/42?ref=newsletter&page=2#comments";
    expect(roundTrip(link)).toBe(link);
  });

  it("reads back non-ASCII text", () => {
    expect(roundTrip("Grüße aus Tokio: 日本語 🙂")).toBe("Grüße aus Tokio: 日本語 🙂");
  });

  it("reads back a long payload that needs a larger code", () => {
    const long = `https://example.com/search?q=${"open-media ".repeat(30)}`;
    expect(roundTrip(long)).toBe(long);
  });

  it("finds nothing in a blank image", () => {
    const blank = { width: 200, height: 200, data: new Uint8ClampedArray(200 * 200 * 4).fill(255) };
    expect(decodeQrPixels(blank)).toBeNull();
  });
});

describe("QR SVG", () => {
  it("draws one square per dark module inside a quiet zone", () => {
    const matrix = encodeQr("https://example.com");
    const svg = qrSvg(matrix);
    const dark = matrix.dark.flat().filter(Boolean).length;
    const side = matrix.size + 8;
    expect(svg).toContain(`viewBox="0 0 ${side} ${side}"`);
    expect(svg.match(/h1v1h-1z/g)).toHaveLength(dark);
  });
});

describe("tryEncodeQr", () => {
  it("returns null for text too long for any code", () => {
    expect(tryEncodeQr("x".repeat(5000))).toBeNull();
  });
});
