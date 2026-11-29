import { useEffect, useState } from "react";
import { siteView, type PageShot } from "../../shared/ipc";

/**
 * Windows: a page's window cannot be drawn through, so while an overlay (the fan, the command
 * bar) hides the pages, the native side sends a picture of each and this draws it where the page
 * was, under the overlay's own dimming.
 */
export function PageBackdrop() {
  const [shots, setShots] = useState<PageShot[]>([]);

  useEffect(() => {
    const unlisten = siteView.onBackdrop(setShots);
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  return (
    <div aria-hidden className="pointer-events-none fixed inset-0">
      {shots.map((shot) => (
        <img
          key={`${shot.x},${shot.y}`}
          src={shot.image}
          alt=""
          draggable={false}
          className="absolute"
          style={{ left: shot.x, top: shot.y, width: shot.width, height: shot.height }}
        />
      ))}
    </div>
  );
}
