import { encode } from "uqr";

export interface QrMatrix {
  size: number;
  dark: boolean[][];
}

export interface QrPixels {
  width: number;
  height: number;
  data: Uint8ClampedArray<ArrayBuffer>;
}

const QUIET_ZONE = 4;
const PNG_MODULE_PIXELS = 12;

/** Encodes text into a QR matrix without its quiet zone. Throws when the text does not fit a code. */
export function encodeQr(text: string): QrMatrix {
  const { size, data } = encode(text, { ecc: "M", boostEcc: true, border: 0 });
  return { size, dark: data };
}

/** Encodes text, or returns null when it does not fit a code. */
export function tryEncodeQr(text: string): QrMatrix | null {
  try {
    return encodeQr(text);
  } catch {
    return null;
  }
}

/** Black modules on white, with the quiet zone, as RGBA pixels. */
export function qrPixels(matrix: QrMatrix, modulePixels: number): QrPixels {
  const side = (matrix.size + QUIET_ZONE * 2) * modulePixels;
  const data = new Uint8ClampedArray(side * side * 4).fill(255);
  matrix.dark.forEach((row, y) =>
    row.forEach((isDark, x) => {
      if (!isDark) return;
      for (let dy = 0; dy < modulePixels; dy++) {
        for (let dx = 0; dx < modulePixels; dx++) {
          const offset =
            (((y + QUIET_ZONE) * modulePixels + dy) * side + (x + QUIET_ZONE) * modulePixels + dx) *
            4;
          data[offset] = 0;
          data[offset + 1] = 0;
          data[offset + 2] = 0;
        }
      }
    }),
  );
  return { width: side, height: side, data };
}

export function qrSvg(matrix: QrMatrix): string {
  const side = matrix.size + QUIET_ZONE * 2;
  const cells = matrix.dark
    .flatMap((row, y) =>
      row.flatMap((isDark, x) => (isDark ? [`M${x + QUIET_ZONE} ${y + QUIET_ZONE}h1v1h-1z`] : [])),
    )
    .join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${side} ${side}" shape-rendering="crispEdges"><rect width="${side}" height="${side}" fill="#fff"/><path fill="#000" d="${cells}"/></svg>`;
}

export function qrPngBlob(matrix: QrMatrix): Promise<Blob> {
  const pixels = qrPixels(matrix, PNG_MODULE_PIXELS);
  const canvas = document.createElement("canvas");
  canvas.width = pixels.width;
  canvas.height = pixels.height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("A 2D canvas is not available");
  context.putImageData(new ImageData(pixels.data, pixels.width, pixels.height), 0, 0);
  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new Error("The QR code could not be drawn"))),
      "image/png",
    );
  });
}
