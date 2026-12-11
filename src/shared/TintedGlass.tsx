import { GlassLayer, type GlassOptics } from "@/components/liquid-glass";
import { usePageBackdrop } from "../features/glass/pageBackdrop";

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

/** The kit's card glass: a rim that bends the picture towards the centre under a light frost. */
const CLEAR_OPTICS: GlassOptics = {
  bendMode: "radial",
  frostMix: 1,
  frostEdge: 1,
  saturation: 1.5,
  refraction: 1,
  bendDepth: 0.7,
  bendCurve: 12,
  dispersion: 0,
  magnify: 0,
  light: 0,
  cursorLight: false,
  borderColor: "#ffffff",
  borderAlpha: 0.45,
  outlineColor: "#000000",
  outlineAlpha: 0.17,
};

/**
 * The glass of a modal surface (the command bar, a dialog, the open fan's button). While a picture
 * of the page is held (`useModalBackdrop`) it is clear glass over that picture, which it really
 * bends; before the picture arrives, and where there is none (desktop, a shielded page), it is the
 * tinted glass. The element's `--glass-tint` is the colour the glass tints with.
 */
export function ModalGlass() {
  const picture = usePageBackdrop((state) => state.url !== null);
  if (!picture) return <TintedGlass />;
  return (
    <GlassLayer
      material="clear"
      swell={false}
      pull={false}
      tint={0.55}
      blur={4}
      optics={CLEAR_OPTICS}
    />
  );
}
