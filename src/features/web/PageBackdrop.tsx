import { useEffect, useState } from "react";
import { useMeasuredRegions } from "../../app/measuredRegions";
import { siteView, type PageShot } from "../../shared/ipc";
import { backdropClip } from "./backdropClip";

/**
 * Windows: a page's window cannot be drawn through, so while an overlay (the fan, the command
 * bar) hides the pages, the native side sends a picture of each and this draws it where the page
 * was, under the overlay's own dimming. While a page is in front the picture is kept out of the
 * holes the page has for the shell's controls (`backdropClip`).
 */
export function PageBackdrop() {
  const [shots, setShots] = useState<PageShot[]>([]);
  const [exposed, setExposed] = useState(false);
  const regions = useMeasuredRegions((state) => state.regions);

  useEffect(() => {
    const unlisten = [siteView.onBackdrop(setShots), siteView.onBackdropExposed(setExposed)];
    return () => {
      for (const pending of unlisten) void pending.then((stop) => stop());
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
          style={{
            left: shot.x,
            top: shot.y,
            width: shot.width,
            height: shot.height,
            clipPath: exposed ? undefined : backdropClip(shot, regions),
          }}
        />
      ))}
    </div>
  );
}
