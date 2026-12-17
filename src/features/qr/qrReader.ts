import jsQR from "jsqr";
import type { QrPixels } from "./qrCode";

const MAX_SIDE = 1600;

type NativeDetector = { detect(source: ImageBitmap): Promise<{ rawValue: string }[]> };
type NativeDetectorConstructor = new (options: { formats: string[] }) => NativeDetector;

export function decodeQrPixels(pixels: QrPixels): string | null {
  return jsQR(pixels.data, pixels.width, pixels.height)?.data ?? null;
}

/**
 * Reads the first QR code in an image file. The platform's BarcodeDetector is tried first where
 * the webview has it; jsQR, which runs locally, answers whenever that finds nothing.
 */
export async function decodeQrImage(file: Blob): Promise<string | null> {
  const bitmap = await createImageBitmap(file);
  try {
    return (await decodeNatively(bitmap)) ?? decodeQrPixels(rasterize(bitmap));
  } finally {
    bitmap.close();
  }
}

async function decodeNatively(bitmap: ImageBitmap): Promise<string | null> {
  const Detector = (globalThis as { BarcodeDetector?: NativeDetectorConstructor }).BarcodeDetector;
  if (!Detector) return null;
  try {
    const [found] = await new Detector({ formats: ["qr_code"] }).detect(bitmap);
    return found?.rawValue ?? null;
  } catch {
    return null;
  }
}

function rasterize(bitmap: ImageBitmap): QrPixels {
  const scale = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
  const width = Math.round(bitmap.width * scale);
  const height = Math.round(bitmap.height * scale);
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (!context) throw new Error("A 2D canvas is not available");
  context.drawImage(bitmap, 0, 0, width, height);
  return { width, height, data: context.getImageData(0, 0, width, height).data };
}
