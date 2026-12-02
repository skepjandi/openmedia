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
}
