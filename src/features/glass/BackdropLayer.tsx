import { useEffect } from "react";
import { useLimitBlock } from "../stats/UsageGuard";
import { setBackdropShielded, usePageBackdrop } from "./pageBackdrop";

/**
 * The picture of the page, laid where the page is (inside its slot), under every panel. It looks
 * like the page it covers, takes no touch, and is what the clear glass over a modal surface bends.
 * It is never drawn over a page a usage limit has shielded.
 */
export function BackdropLayer() {
  const url = usePageBackdrop((state) => state.url);
  const { lock, blocked } = useLimitBlock();
  const shielded = lock !== null || blocked;
  useEffect(() => {
    setBackdropShielded(shielded);
  }, [shielded]);
  if (url === null || shielded) return null;
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute inset-0"
      style={{ backgroundImage: `url(${url})`, backgroundSize: "100% 100%" }}
    />
  );
}
