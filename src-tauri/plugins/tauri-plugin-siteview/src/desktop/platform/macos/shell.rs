//! The shell above the pages, as on mobile: the page views sit under a transparent shell, and a
//! touch (here a click) reaches the shell only where the shell says it has something, and the page
//! everywhere else.
//!
//! Four things make that so on macOS. The shell web view stops painting its own background (a
//! private `WKWebView` key, `drawsBackground`, the one Tauri's `macOSPrivateApi` sets), is kept
//! above every page view, and answers `hitTest:` with nothing outside the interactive regions the
//! shell reports, so AppKit offers the click to the page view underneath instead. Where AppKit
//! does not ask that answer (macOS 27 does not, for clicks and scrolls), the page under the
//! pointer is handed the events itself: a local event monitor gives it the presses, drags and
//! releases before AppKit can drop them, and the shell passes on the scrolls and gestures it
//! receives.

use std::{
    cell::RefCell,
    mem::transmute,
    ptr::{null, null_mut},
    sync::{
        Mutex, Once, OnceLock, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

use block2::RcBlock;
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool, Imp, MessageReceiver, Sel},
    sel,
};
use objc2_foundation::{NSEdgeInsets, NSNumber, NSPoint, NSRect, NSString};
use objc2_web_kit::WKWebView;

use crate::Rect;

/// Where the shell wants clicks, in the shell's own CSS pixels.
static REGIONS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());
/// The shell's `WKWebView`, which is the only view whose `hitTest:` is filtered.
static SHELL: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: OnceLock<Imp> = OnceLock::new();
static HOOKED: Once = Once::new();

type HitTest = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, NSPoint) -> *mut AnyObject;

pub fn set_regions(regions: Vec<Rect>) {
    *REGIONS.lock().unwrap_or_else(PoisonError::into_inner) = regions;
}

/// Whether a click at `point` (in the shell's superview) falls on something the shell drew.
fn shell_wants(view: *mut AnyObject, point: NSPoint) -> bool {
    // SAFETY: `view` is the live shell view AppKit is hit-testing; these are plain geometry reads.
    let (x, y) = unsafe {
        let view = &*view;
        let superview: *mut AnyObject = msg_send![view, superview];
        let local: NSPoint = msg_send![view, convertPoint: point, fromView: superview];
        let flipped: bool = msg_send![view, isFlipped];
        let bounds: NSRect = msg_send![view, bounds];
        let insets: NSEdgeInsets = msg_send![view, safeAreaInsets];
        let from_top = if flipped {
            local.y
        } else {
            bounds.size.height - local.y
        };
        (local.x - insets.left, from_top - insets.top)
    };
    REGIONS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|r| x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height)
}

extern "C-unwind" fn hit_test(this: *mut AnyObject, sel: Sel, point: NSPoint) -> *mut AnyObject {
    let Some(original) = ORIGINAL.get() else {
        return null_mut();
    };
    // SAFETY: `ORIGINAL` is this very method's previous implementation, with this signature.
    let original: HitTest = unsafe { transmute(*original) };
    // SAFETY: calling the previous implementation with the arguments AppKit gave us.
    let hit = unsafe { original(this, sel, point) };
    if hit.is_null() || this as usize != SHELL.load(Ordering::Acquire) || shell_wants(this, point) {
        hit
    } else {
        null_mut()
    }
}

/// Replaces `hitTest:` on the shell's view class. Page views share that class, so the
/// replacement lets every view but the shell through untouched.
fn hook_hit_test(view: &WKWebView) {
    HOOKED.call_once(|| {
        // SAFETY: `view` is an object; its class and method table are read, and the replacement
        // has the signature of `hitTest:`.
        unsafe {
            let object = &*(view as *const WKWebView).cast::<AnyObject>();
            let class = object.class();
            let Some(method) = class.instance_method(sel!(hitTest:)) else {
                return;
            };
            let _ = ORIGINAL.set(method.implementation());
            let replacement: Imp = transmute(hit_test as extern "C-unwind" fn(_, _, _) -> _);
            let added = objc2::ffi::class_addMethod(
                (class as *const objc2::runtime::AnyClass).cast_mut(),
                sel!(hitTest:),
                replacement,
                objc2::ffi::method_getTypeEncoding(method),
            );
            if !added.as_bool() {
                method.set_implementation(replacement);
            }
        }
    });
}

/// The pages VoiceOver must not read now, by address (see `set_read_aloud`).
static SILENCED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static CHILDREN: OnceLock<Imp> = OnceLock::new();
static CHILDREN_HOOKED: Once = Once::new();

type Children = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject;

/// Whether VoiceOver may read the page `view`. The shell draws over the live page, so a page that
/// lies wholly behind Settings, the guide or a sheet would otherwise still be read and pressed.
///
/// WebKit ignores `setAccessibilityHidden:`, and an empty `setAccessibilityChildren:` cannot be
/// taken back (checked on macOS 27), so the page's own answer is replaced while it is covered.
pub fn set_read_aloud(view: &WKWebView, readable: bool) {
    let address = view as *const WKWebView as usize;
    let mut silenced = SILENCED.lock().unwrap_or_else(PoisonError::into_inner);
    silenced.retain(|page| *page != address);
    if !readable {
        silenced.push(address);
    }
}

extern "C-unwind" fn accessibility_children(this: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    let silenced = SILENCED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(&(this as usize));
    if silenced {
        // SAFETY: an autoreleased empty array, which is what the method returns.
        return unsafe { msg_send![class!(NSArray), array] };
    }
    let Some(original) = CHILDREN.get() else {
        return null_mut();
    };
    // SAFETY: `CHILDREN` is this very method's previous implementation, with this signature.
    unsafe { transmute::<Imp, Children>(*original)(this, sel) }
}

/// Replaces `accessibilityChildren` on the web views' class, for `set_read_aloud`.
fn hook_children(view: &WKWebView) {
    CHILDREN_HOOKED.call_once(|| {
        // SAFETY: same pattern as `hook_hit_test`; the replacement has the signature of
        // `accessibilityChildren`.
        unsafe {
            let object = &*(view as *const WKWebView).cast::<AnyObject>();
            let class = object.class();
            let Some(method) = class.instance_method(sel!(accessibilityChildren)) else {
                return;
            };
            let _ = CHILDREN.set(method.implementation());
            let replacement: Imp =
                transmute(accessibility_children as extern "C-unwind" fn(_, _) -> _);
            let added = objc2::ffi::class_addMethod(
                (class as *const objc2::runtime::AnyClass).cast_mut(),
                sel!(accessibilityChildren),
                replacement,
                objc2::ffi::method_getTypeEncoding(method),
            );
            if !added.as_bool() {
                method.set_implementation(replacement);
            }
        }
    });
}

/// How an event relates to the others of its gesture: a press starts a sequence that its drags
/// and its release belong to, and the rest stand alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Press,
    Drag,
    Release,
    Standalone,
}

const ROUTED: usize = 16;
type EventHandler = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);
static ROUTED_ORIGINALS: [OnceLock<Imp>; ROUTED] = [const { OnceLock::new() }; ROUTED];
static ROUTED_HOOKED: Once = Once::new();
static POINTER_MONITORED: Once = Once::new();

thread_local! {
    /// The page that took the last press, so the drags and the release that follow reach it too.
    static CAPTURED: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// The events AppKit hands to the view it hit-tests under the pointer.
fn routed_events() -> [(Sel, Phase); ROUTED] {
    [
        (sel!(mouseDown:), Phase::Press),
        (sel!(mouseDragged:), Phase::Drag),
        (sel!(mouseUp:), Phase::Release),
        (sel!(rightMouseDown:), Phase::Press),
        (sel!(rightMouseDragged:), Phase::Drag),
        (sel!(rightMouseUp:), Phase::Release),
        (sel!(otherMouseDown:), Phase::Press),
        (sel!(otherMouseDragged:), Phase::Drag),
        (sel!(otherMouseUp:), Phase::Release),
        (sel!(scrollWheel:), Phase::Standalone),
        (sel!(magnifyWithEvent:), Phase::Standalone),
        (sel!(smartMagnifyWithEvent:), Phase::Standalone),
        (sel!(rotateWithEvent:), Phase::Standalone),
        (sel!(swipeWithEvent:), Phase::Standalone),
        (sel!(beginGestureWithEvent:), Phase::Standalone),
        (sel!(endGestureWithEvent:), Phase::Standalone),
    ]
}

/// The web view, other than the shell, that is showing under the pointer of `event`: `None`
/// where the shell drew something (it keeps the event) or no page is.
///
/// # Safety
/// `shell` and `event` are live AppKit objects, and this runs on the main thread.
unsafe fn page_under_pointer(
    shell: *mut AnyObject,
    event: *mut AnyObject,
) -> Option<Retained<AnyObject>> {
    // SAFETY: plain geometry and view-tree reads of live views; nothing is kept but a retain.
    unsafe {
        let location: NSPoint = msg_send![event, locationInWindow];
        let parent: *mut AnyObject = msg_send![shell, superview];
        if parent.is_null() {
            return None;
        }
        let in_parent: NSPoint =
            msg_send![parent, convertPoint: location, fromView: null::<AnyObject>()];
        if shell_wants(shell, in_parent) {
            return None;
        }
        let siblings: *mut AnyObject = msg_send![parent, subviews];
        let count: usize = msg_send![siblings, count];
        for position in (0..count).rev() {
            let view: *mut AnyObject = msg_send![siblings, objectAtIndex: position];
            let is_page: bool = msg_send![view, isKindOfClass: class!(WKWebView)];
            let hidden: bool = msg_send![view, isHidden];
            if view == shell || !is_page || hidden {
                continue;
            }
            let local: NSPoint =
                msg_send![view, convertPoint: location, fromView: null::<AnyObject>()];
            let bounds: NSRect = msg_send![view, bounds];
            if local.x >= 0.0
                && local.y >= 0.0
                && local.x <= bounds.size.width
                && local.y <= bounds.size.height
            {
                return Retained::retain(view);
            }
        }
        None
    }
}

/// Gives an event the shell was handed to the page under the pointer, unless the shell drew
/// something there. The press that picks a page also moves the keyboard to it, as a click on a
/// page does anywhere else. Returns whether a page took the event.
///
/// # Safety
/// `shell` and `event` are live AppKit objects, and this runs on the main thread.
unsafe fn route_to_page(
    shell: *mut AnyObject,
    phase: Phase,
    sel: Sel,
    event: *mut AnyObject,
) -> bool {
    let page = match phase {
        Phase::Drag | Phase::Release => CAPTURED.with(|captured| captured.borrow().clone()),
        // SAFETY: the caller's guarantee.
        Phase::Press | Phase::Standalone => unsafe { page_under_pointer(shell, event) },
    };
    if phase == Phase::Press {
        CAPTURED.with(|captured| *captured.borrow_mut() = page.clone());
    }
    let Some(page) = page else {
        return false;
    };
    // SAFETY: `page` is a live web view and `sel` takes one event, like every selector routed.
    unsafe {
        if phase == Phase::Press {
            let window: *mut AnyObject = msg_send![&*page, window];
            if !window.is_null() {
                let _: Bool = msg_send![window, makeFirstResponder: &*page];
            }
        }
        MessageReceiver::send_message::<_, ()>(&*page, sel, (event,));
    }
    if phase == Phase::Release {
        CAPTURED.with(|captured| *captured.borrow_mut() = None);
    }
    true
}

extern "C-unwind" fn forward_event(this: *mut AnyObject, sel: Sel, event: *mut AnyObject) {
    let events = routed_events();
    let Some(index) = events.iter().position(|(routed, _)| *routed == sel) else {
        return;
    };
    // SAFETY: AppKit delivers a live event to a live view on the main thread, and an original is
    // the previous implementation of this very selector.
    unsafe {
        if this as usize == SHELL.load(Ordering::Acquire)
            && route_to_page(this, events[index].1, sel, event)
        {
            return;
        }
        if let Some(original) = ROUTED_ORIGINALS[index].get() {
            transmute::<Imp, EventHandler>(*original)(this, sel, event);
        }
    }
}

/// The pointer events a page takes by `NSEventType`: the press, the drag and the release of each
/// button, with the selector the page gets them under.
fn pointer_event(kind: usize) -> Option<(Phase, Sel)> {
    match kind {
        1 => Some((Phase::Press, sel!(mouseDown:))),
        2 => Some((Phase::Release, sel!(mouseUp:))),
        3 => Some((Phase::Press, sel!(rightMouseDown:))),
        4 => Some((Phase::Release, sel!(rightMouseUp:))),
        6 => Some((Phase::Drag, sel!(mouseDragged:))),
        7 => Some((Phase::Drag, sel!(rightMouseDragged:))),
        25 => Some((Phase::Press, sel!(otherMouseDown:))),
        26 => Some((Phase::Release, sel!(otherMouseUp:))),
        27 => Some((Phase::Drag, sel!(otherMouseDragged:))),
        _ => None,
    }
}

/// Hands a pointer event of the shell's key window to the page under it. Returns whether a page
/// took it, which means AppKit must not dispatch it.
///
/// # Safety
/// `event` is a live `NSEvent`, and this runs on the main thread.
unsafe fn take_pointer_event(event: *mut AnyObject) -> bool {
    // SAFETY: reads of the event and of the shell's window; `route_to_page` has its own contract.
    unsafe {
        let shell = SHELL.load(Ordering::Acquire) as *mut AnyObject;
        if shell.is_null() {
            return false;
        }
        let kind: usize = MessageReceiver::send_message(&*event, Sel::register(c"type"), ());
        let Some((phase, selector)) = pointer_event(kind) else {
            return false;
        };
        let window: *mut AnyObject = msg_send![shell, window];
        let event_window: *mut AnyObject = msg_send![&*event, window];
        if window.is_null() || window != event_window {
            return false;
        }
        let key: bool = msg_send![window, isKeyWindow];
        key && route_to_page(shell, phase, selector, event)
    }
}

/// Delivers the shell window's pointer presses, drags and releases to the page under them from a
/// local event monitor, which runs before AppKit dispatches an event.
///
/// Dispatch alone dropped one press on macOS 27: after typing in a page's field, the first press
/// on the page reached no view at all (no `mouseDown:` ran anywhere) while the shell sat under
/// the pointer and the page held the keyboard. Pressing Escape or Tab first, or not typing,
/// avoided it. A press the monitor hands over is never dispatched, and the shell's own
/// `mouseDown:` hook stays for a press that comes while the window is not yet key.
fn hook_pointer_events() {
    POINTER_MONITORED.call_once(|| {
        let handler = RcBlock::new(|event: *mut AnyObject| -> *mut AnyObject {
            // SAFETY: AppKit hands a monitor a live event on the main thread.
            if unsafe { take_pointer_event(event) } {
                null_mut()
            } else {
                event
            }
        });
        let mask = [1_u32, 2, 3, 4, 6, 7, 25, 26, 27]
            .iter()
            .fold(0_u64, |mask, kind| mask | 1 << kind);
        // SAFETY: AppKit copies the block, and the monitor stays installed for the process.
        unsafe {
            let _: *mut AnyObject = msg_send![
                class!(NSEvent),
                addLocalMonitorForEventsMatchingMask: mask,
                handler: &*handler
            ];
        }
    });
}

/// Makes the shell hand on every click, drag and scroll that reaches it where it drew nothing.
///
/// macOS 27 no longer asks a view class's `hitTest:` replacement added at run time: AppKit's own
/// hit test calls the original `WKWebView` implementation, which answers the shell for every
/// point, so the transparent shell took each event and the page under it never saw one. Pages
/// share this class, so the replacement lets every view but the shell through.
fn hook_routed_events(view: &WKWebView) {
    ROUTED_HOOKED.call_once(|| {
        // SAFETY: same pattern as `hook_hit_test`; each replacement has the signature of the
        // event handler it replaces.
        unsafe {
            let object = &*(view as *const WKWebView).cast::<AnyObject>();
            let class = object.class();
            let replacement: Imp = transmute(forward_event as extern "C-unwind" fn(_, _, _));
            for (original, (selector, _)) in ROUTED_ORIGINALS.iter().zip(routed_events()) {
                let Some(method) = class.instance_method(selector) else {
                    continue;
                };
                let _ = original.set(method.implementation());
                let added = objc2::ffi::class_addMethod(
                    (class as *const objc2::runtime::AnyClass).cast_mut(),
                    selector,
                    replacement,
                    objc2::ffi::method_getTypeEncoding(method),
                );
                if !added.as_bool() {
                    method.set_implementation(replacement);
                }
            }
        }
    });
}

/// Makes the shell transparent, filters its clicks and keeps it above every page view. Call it
/// on the main thread with the shell's `WKWebView`, and again after every page view is added
/// (a new view goes on top).
pub fn prepare(view: &WKWebView) {
    SHELL.store(view as *const WKWebView as usize, Ordering::Release);
    hook_hit_test(view);
    hook_routed_events(view);
    hook_pointer_events();
    hook_children(view);
    // SAFETY: a KVC write of a boolean, and a re-add of the shell above its siblings, on the
    // main thread.
    unsafe {
        let off = NSNumber::numberWithBool(false);
        let _: () =
            msg_send![view, setValue: &*off, forKey: &*NSString::from_str("drawsBackground")];
        let superview: *mut AnyObject = msg_send![view, superview];
        if !superview.is_null() {
            let above: isize = 1;
            let _: () = msg_send![superview, addSubview: view, positioned: above, relativeTo: null::<AnyObject>()];
        }
    }
}
