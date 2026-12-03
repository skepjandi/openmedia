//! Where the page sits in the window and when the shell has taken the keyboard.
//!
//! On macOS the shell is a transparent layer above the page (see `platform/macos/shell.rs`), so
//! overlays such as the command bar, Settings and the fan draw over the page, as on mobile. What
//! the plugin still has to know is whether one of them is open: the keyboard belongs to it then,
//! not to the page. Windows and Linux cannot do that: Linux keeps the page clear of the shell's
//! controls with `fit_page`, Windows cuts `holes` through the full-size page.

use crate::Rect;

/// A region this share of the page, in both directions, is an overlay rather than a control.
const OVERLAY_SHARE: f64 = 0.6;

/// True when any region spans most of `page`: a sheet, the command bar or the fan's backdrop.
/// The floating button, the back button and a docked panel are too small to count.
pub fn overlay_open(page: &Rect, regions: &[Rect]) -> bool {
    regions.iter().any(|region| {
        region.width >= page.width * OVERLAY_SHARE && region.height >= page.height * OVERLAY_SHARE
    })
}

/// A rectangle a native view can take: finite, not negative, at least one pixel across.
pub fn usable(rect: Rect) -> Option<Rect> {
    let finite = [rect.x, rect.y, rect.width, rect.height]
        .iter()
        .all(|value| value.is_finite());
    finite.then(|| Rect {
        x: rect.x.max(0.0),
        y: rect.y.max(0.0),
        width: rect.width.max(1.0),
        height: rect.height.max(1.0),
    })
}

fn intersection(a: &Rect, b: &Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (
        (a.x + a.width).min(b.x + b.width),
        (a.y + a.height).min(b.y + b.height),
    );
    (right > x && bottom > y).then_some(Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

/// Where the shell's controls lie on `page`, in the page's own coordinates: the parts of the page a
/// view must not cover. A region that is an overlay is left out (the page is hidden for those).
pub fn holes(page: &Rect, regions: &[Rect]) -> Vec<Rect> {
    regions
        .iter()
        .filter(|region| !overlay_open(page, std::slice::from_ref(region)))
        .filter_map(|region| intersection(page, region))
        .map(|hole| Rect {
            x: hole.x - page.x,
            y: hole.y - page.y,
            ..hole
        })
        .collect()
}

/// The largest button, in logical pixels in both directions, whose hole is cut round. The floating
/// button held (64 px grown by 1.3, plus 8 px of touch padding on each side) is 99.2 px across and
/// must still be round: a rounded square there showed the shell's white in its four corners.
const ROUND_LIMIT: f64 = 104.0;
/// The corner of a hole for a panel too big to be a button.
#[cfg(any(windows, test))]
const PANEL_CORNER: f64 = 16.0;

/// The corner radius a hole is cut with. The shell reports boxes, not shapes, and a square hole
/// round a round button would show the shell's own background in its corners.
#[cfg(any(windows, test))]
pub fn corner_radius(hole: &Rect) -> f64 {
    let shortest = hole.width.min(hole.height);
    if hole.width.max(hole.height) <= ROUND_LIMIT {
        shortest / 2.0
    } else {
        PANEL_CORNER.min(shortest / 2.0)
    }
}

/// How far outside a hole the colour that fills it is read, in logical pixels.
#[cfg(any(windows, test))]
const FILL_BAND: f64 = 8.0;

/// Whether a point lies in `hole` grown by `grow` on every side, with the corners of radius `radius`.
#[cfg(any(windows, test))]
fn in_round_rect(x: f64, y: f64, hole: &Rect, radius: f64, grow: f64) -> bool {
    let (half_width, half_height) = (hole.width / 2.0 + grow, hole.height / 2.0 + grow);
    let (centre_x, centre_y) = (hole.x + hole.width / 2.0, hole.y + hole.height / 2.0);
    let corner = radius + grow;
    let beyond_x = ((x - centre_x).abs() - (half_width - corner)).max(0.0);
    let beyond_y = ((y - centre_y).abs() - (half_height - corner)).max(0.0);
    beyond_x * beyond_x + beyond_y * beyond_y <= corner * corner
}

/// Paints each hole of a picture of the page (BGRA, `width` by `height` device pixels) with the
/// average colour just outside it. A picture of a page whose window has a hole holds what shows
/// through the hole: the shell's own button, which then sat under the live one as a smaller ring
/// with a dash of the hold's first moment. Holes are in the page's logical pixels, `scale` makes
/// device pixels.
#[cfg(any(windows, test))]
pub fn fill_holes(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    holes: &[(Rect, f64)],
    scale: f64,
) {
    for (hole, radius) in holes {
        let reach = hole.width.max(hole.height) / 2.0 + FILL_BAND + 1.0;
        let (centre_x, centre_y) = (hole.x + hole.width / 2.0, hole.y + hole.height / 2.0);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a window is far smaller than usize, and the bounds are clamped at zero"
        )]
        let (left, right, top, bottom) = (
            (((centre_x - reach) * scale).floor().max(0.0)) as usize,
            ((((centre_x + reach) * scale).ceil().max(0.0)) as usize).min(width),
            (((centre_y - reach) * scale).floor().max(0.0)) as usize,
            ((((centre_y + reach) * scale).ceil().max(0.0)) as usize).min(height),
        );
        let (mut sum, mut count) = ([0_u64; 3], 0_u64);
        for row in top..bottom {
            for column in left..right {
                let (x, y) = (column as f64 / scale, row as f64 / scale);
                if in_round_rect(x, y, hole, *radius, 0.0)
                    || !in_round_rect(x, y, hole, *radius, FILL_BAND)
                {
                    continue;
                }
                let at = (row * width + column) * 4;
                for (total, byte) in sum.iter_mut().zip(&pixels[at..at + 3]) {
                    *total += u64::from(*byte);
                }
                count += 1;
            }
        }
        if count == 0 {
            continue;
        }
        let mean = sum.map(|total| u8::try_from(total / count).unwrap_or(u8::MAX));
        for row in top..bottom {
            for column in left..right {
                let (x, y) = (column as f64 / scale, row as f64 / scale);
                if in_round_rect(x, y, hole, *radius, 0.0) {
                    let at = (row * width + column) * 4;
                    pixels[at..at + 3].copy_from_slice(&mean);
                }
            }
        }
    }
}

/// How far a control's centre may move between two reports and still be the same control.
const SAME_CENTRE: f64 = 3.0;

/// Whether a control the size of a button grew between two reports of the shell's regions: the
/// floating button is pressed (and grows) before it opens the fan or the command bar.
pub fn pressed(before: &[Rect], now: &[Rect]) -> bool {
    let centre = |rect: &Rect| (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    now.iter().any(|region| {
        let (x, y) = centre(region);
        region.width.max(region.height) <= ROUND_LIMIT
            && before.iter().any(|old| {
                let (old_x, old_y) = centre(old);
                (x - old_x).abs() <= SAME_CENTRE
                    && (y - old_y).abs() <= SAME_CENTRE
                    && region.width > old.width + 1.0
            })
    })
}

/// The least of the page a view may keep when making room for the shell's controls.
const MIN_KEPT_SHARE: f64 = 0.4;

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The four ways to cut `region` out of `fit`: keep what lies right of it, left of it, below it,
/// or above it.
fn cuts(fit: &Rect, region: &Rect) -> [Rect; 4] {
    let (fit_right, fit_bottom) = (fit.x + fit.width, fit.y + fit.height);
    let (region_right, region_bottom) = (region.x + region.width, region.y + region.height);
    [
        Rect {
            x: region_right,
            width: fit_right - region_right,
            ..*fit
        },
        Rect {
            width: region.x - fit.x,
            ..*fit
        },
        Rect {
            y: region_bottom,
            height: fit_bottom - region_bottom,
            ..*fit
        },
        Rect {
            height: region.y - fit.y,
            ..*fit
        },
    ]
}

/// The grid, in logical pixels, a steadied control's edges are put on.
#[cfg(any(target_os = "linux", test))]
const STEADY_GRID: f64 = 8.0;

/// The regions a trimmed page is fitted around: a control the size of a button is taken at the
/// size it has held (`ROUND_LIMIT` across, round its centre), so the floating button growing in
/// place as it is pressed does not shrink the page, and the page does not reflow under it.
#[cfg(any(target_os = "linux", test))]
pub fn steady(regions: &[Rect]) -> Vec<Rect> {
    regions
        .iter()
        .map(|region| {
            if region.width.max(region.height) > ROUND_LIMIT {
                return *region;
            }
            // On a grid, so the half pixel by which a grown button's centre may differ from its
            // resting one does not move the edge a pixel.
            let on_grid = |edge: f64| (edge / STEADY_GRID).round() * STEADY_GRID;
            Rect {
                x: on_grid(region.x + region.width / 2.0 - ROUND_LIMIT / 2.0),
                y: on_grid(region.y + region.height / 2.0 - ROUND_LIMIT / 2.0),
                width: ROUND_LIMIT,
                height: ROUND_LIMIT,
            }
        })
        .collect()
}

/// Where a trimmed page sits given the shell's regions now: the controls the page is fitted
/// around, without the sheets and backdrops that cover the whole window (those hide the page).
#[cfg(any(target_os = "linux", test))]
pub fn trimmed(page: &Rect, regions: &[Rect]) -> Rect {
    let controls: Vec<Rect> = regions
        .iter()
        .filter(|region| !overlay_open(page, std::slice::from_ref(region)))
        .copied()
        .collect();
    fit_page(page, &steady(&controls))
}

/// Where a page view can sit so the shell's controls stay reachable. A web view on Windows or
/// Linux cannot let clicks through to what lies under it, so it would bury every control the
/// shell floats over the page. Each region that touches the page is cut out by trimming the one
/// side that costs the least page; a region that cannot be cleared without leaving less than 40%
/// of the page in either direction is left under it.
pub fn fit_page(page: &Rect, regions: &[Rect]) -> Rect {
    let (min_width, min_height) = (page.width * MIN_KEPT_SHARE, page.height * MIN_KEPT_SHARE);
    regions.iter().fold(*page, |fit, region| {
        if !overlaps(&fit, region) {
            return fit;
        }
        cuts(&fit, region)
            .into_iter()
            .filter(|cut| cut.width >= min_width && cut.height >= min_height)
            .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
            .unwrap_or(fit)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };

    fn region(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_full_screen_overlay_is_open() {
        assert!(overlay_open(&PAGE, &[region(0.0, 0.0, 800.0, 600.0)]));
    }

    #[test]
    fn the_floating_button_and_a_docked_panel_are_not_overlays() {
        assert!(!overlay_open(&PAGE, &[region(720.0, 300.0, 80.0, 80.0)]));
        assert!(!overlay_open(&PAGE, &[region(12.0, 520.0, 776.0, 76.0)]));
    }

    #[test]
    fn a_tall_but_narrow_panel_is_not_an_overlay() {
        assert!(!overlay_open(&PAGE, &[region(0.0, 0.0, 200.0, 600.0)]));
    }

    #[test]
    fn no_regions_is_no_overlay() {
        assert!(!overlay_open(&PAGE, &[]));
    }

    #[test]
    fn unusable_rectangles_are_refused_or_clamped() {
        assert_eq!(usable(region(f64::NAN, 0.0, 10.0, 10.0)), None);
        assert_eq!(
            usable(region(-5.0, -5.0, 0.0, -3.0)),
            Some(region(0.0, 0.0, 1.0, 1.0))
        );
    }

    #[test]
    fn a_docked_panel_costs_the_page_its_bottom_strip() {
        assert_eq!(
            fit_page(&PAGE, &[region(12.0, 520.0, 776.0, 76.0)]),
            region(0.0, 0.0, 800.0, 520.0)
        );
    }

    #[test]
    fn a_floating_button_at_the_edge_costs_a_narrow_strip() {
        assert_eq!(
            fit_page(&PAGE, &[region(720.0, 300.0, 80.0, 80.0)]),
            region(0.0, 0.0, 720.0, 600.0)
        );
    }

    #[test]
    fn controls_outside_the_page_leave_it_whole() {
        assert_eq!(fit_page(&PAGE, &[region(0.0, 700.0, 800.0, 60.0)]), PAGE);
    }

    #[test]
    fn a_control_that_would_cost_most_of_the_page_stays_under_it() {
        assert_eq!(fit_page(&PAGE, &[region(300.0, 200.0, 200.0, 200.0)]), PAGE);
    }

    #[test]
    fn holes_are_in_the_pages_own_coordinates() {
        let page = region(100.0, 50.0, 800.0, 600.0);
        assert_eq!(
            holes(&page, &[region(820.0, 350.0, 80.0, 80.0)]),
            vec![region(720.0, 300.0, 80.0, 80.0)]
        );
    }

    #[test]
    fn a_hole_is_only_the_part_that_lies_on_the_page() {
        assert_eq!(
            holes(&PAGE, &[region(760.0, 300.0, 80.0, 80.0)]),
            vec![region(760.0, 300.0, 40.0, 80.0)]
        );
    }

    #[test]
    fn controls_off_the_page_and_overlays_leave_no_hole() {
        assert!(holes(&PAGE, &[region(0.0, 700.0, 800.0, 60.0)]).is_empty());
        assert!(holes(&PAGE, &[region(0.0, 0.0, 800.0, 600.0)]).is_empty());
    }

    #[test]
    fn a_button_is_cut_round_and_a_big_panel_gets_a_small_corner() {
        assert_eq!(corner_radius(&region(0.0, 0.0, 56.0, 56.0)), 28.0);
        assert_eq!(corner_radius(&region(0.0, 0.0, 300.0, 40.0)), PANEL_CORNER);
        assert_eq!(corner_radius(&region(0.0, 0.0, 300.0, 20.0)), 10.0);
        assert_eq!(corner_radius(&region(0.0, 0.0, 400.0, 300.0)), PANEL_CORNER);
    }

    #[test]
    fn the_floating_button_held_is_still_cut_round() {
        let held = region(0.0, 0.0, 64.0 * 1.3 + 16.0, 64.0 * 1.3 + 16.0);
        assert_eq!(corner_radius(&held), held.width / 2.0);
    }

    #[test]
    fn a_button_that_grows_in_place_is_pressed() {
        let rest = region(700.0, 300.0, 80.0, 80.0);
        assert!(pressed(&[rest], &[region(699.0, 299.0, 82.0, 82.0)]));
        assert!(!pressed(&[rest], &[rest]));
        assert!(!pressed(&[rest], &[region(700.0, 300.0, 79.0, 79.0)]));
    }

    #[test]
    fn a_button_that_moves_or_a_panel_that_grows_is_not_pressed() {
        let rest = region(700.0, 300.0, 80.0, 80.0);
        assert!(!pressed(&[rest], &[region(740.0, 330.0, 82.0, 82.0)]));
        let panel = region(0.0, 500.0, 700.0, 80.0);
        assert!(!pressed(&[panel], &[region(0.0, 490.0, 700.0, 100.0)]));
        assert!(!pressed(&[], &[rest]));
    }

    #[test]
    fn a_hole_in_a_picture_is_painted_with_the_colour_round_it() {
        let (width, height) = (40_usize, 40_usize);
        let mut pixels = vec![0_u8; width * height * 4];
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = [10, 20, 30, 255];
        }
        let hole = region(10.0, 10.0, 12.0, 12.0);
        for row in 10..22 {
            for column in 10..22 {
                let at = (row * width + column) * 4;
                pixels[at..at + 3].copy_from_slice(&[200, 100, 50]);
            }
        }
        fill_holes(&mut pixels, width, height, &[(hole, 0.0)], 1.0);
        let at = |column: usize, row: usize| (row * width + column) * 4;
        assert_eq!(&pixels[at(16, 16)..at(16, 16) + 3], &[10, 20, 30]);
        assert_eq!(&pixels[at(2, 2)..at(2, 2) + 3], &[10, 20, 30]);
        assert_eq!(pixels[at(16, 16) + 3], 255);
    }

    #[test]
    fn a_hole_outside_the_picture_changes_nothing() {
        let mut pixels = vec![7_u8; 8 * 8 * 4];
        fill_holes(
            &mut pixels,
            8,
            8,
            &[(region(100.0, 100.0, 12.0, 12.0), 6.0)],
            1.0,
        );
        assert!(pixels.iter().all(|byte| *byte == 7));
    }

    #[test]
    fn several_controls_are_cleared_in_turn() {
        assert_eq!(
            fit_page(
                &PAGE,
                &[
                    region(12.0, 520.0, 776.0, 76.0),
                    region(720.0, 300.0, 80.0, 80.0)
                ]
            ),
            region(0.0, 0.0, 720.0, 520.0)
        );
    }

    #[test]
    fn a_button_pressed_and_grown_in_place_leaves_the_fitted_page_as_it_was() {
        let at_rest = [region(712.0, 415.0, 80.0, 80.0)];
        let held = [region(702.5, 405.5, 99.0, 99.0)];
        assert_eq!(
            fit_page(&PAGE, &steady(&at_rest)),
            fit_page(&PAGE, &steady(&held))
        );
    }

    #[test]
    fn a_panel_is_left_as_big_as_it_is_when_steadied() {
        let panel = region(12.0, 520.0, 776.0, 76.0);
        assert_eq!(steady(&[panel]), vec![panel]);
    }

    #[test]
    fn a_trimmed_page_ignores_a_sheet_that_covers_the_window() {
        let button = region(712.0, 415.0, 80.0, 80.0);
        let sheet = region(-8.0, -8.0, 816.0, 616.0);
        assert_eq!(trimmed(&PAGE, &[button, sheet]), trimmed(&PAGE, &[button]));
        assert!(trimmed(&PAGE, &[button]).width < PAGE.width);
    }

    #[test]
    fn a_half_pixel_of_difference_in_the_centre_leaves_the_fitted_page_as_it_was() {
        let a = [region(1012.0, 446.0, 80.0, 80.0)];
        let b = [region(1002.0, 436.0, 99.0, 99.0)];
        let wide = Rect {
            x: 0.0,
            y: 0.0,
            width: 1100.0,
            height: 735.0,
        };
        assert_eq!(fit_page(&wide, &steady(&a)), fit_page(&wide, &steady(&b)));
    }
}
