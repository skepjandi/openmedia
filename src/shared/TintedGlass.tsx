import { GlassLayer } from "@/components/liquid-glass";

/**
 * The tinted glass of a floating panel or button. Put it first in an element that carries
 * `data-glass-host` and a `background-color` (the `glass`, `fab` and `fab-glass` classes): once the
 * glass draws, that fill, border and shadow give way to it, and until then (or without WebGL2)
 * they are the element's whole look. The glass's body is translucent (`--glass-body` in
 * `index.css`) over a frosted layer, so where the platform lets the shell's backdrop filter see the
 * page (iOS, macOS) the page shows through it blurred.
 */
export function TintedGlass() {
  return (
    <>
      <GlassLayer material="tinted" swell={false} pull={false} />
      <span aria-hidden="true" className="glass-frost" />
    </>
  );
}
