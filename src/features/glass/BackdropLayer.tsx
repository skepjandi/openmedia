import { usePageBackdrop } from "./pageBackdrop";

/**
 * The picture of the page, laid where the page is (inside its slot), under every panel. It looks
 * like the page it covers, takes no touch, and is what the clear glass over a modal surface bends.
 */
export function PageBackdrop() {
  const url = usePageBackdrop((state) => state.url);
  if (url === null) return null;
  return (
    <div
      aria-hidden="true"
      className="pointer-events-none absolute inset-0"
      style={{ backgroundImage: `url(${url})`, backgroundSize: "100% 100%" }}
    />
  );
}
