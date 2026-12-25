//! `alert`, `confirm` and `prompt` on macOS. WebKit leaves these to the web view's UI delegate, and
//! wry's delegate answers none of them, so without this `alert` shows nothing, `confirm` is always
//! refused and `prompt` is always empty. The answers are added to the delegate's class.

use std::{cell::RefCell, mem::transmute, sync::Once};

use block2::{Block, RcBlock};
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool, Imp, Sel},
    sel,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use objc2_web_kit::WKWebView;

/// `NSAlertFirstButtonReturn`: the OK button, which is added first.
const FIRST_BUTTON: isize = 1000;
/// The type encodings of the delegate methods: self, selector, then objects and a block.
const FOUR_ARGUMENTS: &std::ffi::CStr = c"v@:@@@@?";
const FIVE_ARGUMENTS: &std::ffi::CStr = c"v@:@@@@@?";

type Alerted = Block<dyn Fn()>;
type Confirmed = Block<dyn Fn(Bool)>;
type Prompted = Block<dyn Fn(*mut NSString)>;

static ADDED: Once = Once::new();

enum Question {
    Alert,
    Confirm,
    Prompt(Option<Retained<NSString>>),
}

/// What the reader answered: nothing when the dialog was cancelled or never shown, else the text
/// typed in a prompt (empty for the other two).
type Answer = Option<Retained<NSString>>;

/// Teaches the page's UI delegate to show the dialogs. Call it on the main thread for each page.
pub fn answer(view: &WKWebView) {
    // SAFETY: the delegate is wry's live object, which wry keeps for as long as the view; the
    // methods added have the signatures WebKit calls them with.
    unsafe {
        let delegate: Option<Retained<AnyObject>> = msg_send![view, UIDelegate];
        let Some(delegate) = delegate else {
            return;
        };
        ADDED.call_once(|| {
            let class = (delegate.class() as *const AnyClass).cast_mut();
            let alert: Imp = transmute(on_alert as extern "C-unwind" fn(_, _, _, _, _, _));
            let confirm: Imp = transmute(on_confirm as extern "C-unwind" fn(_, _, _, _, _, _));
            let prompt: Imp = transmute(on_prompt as extern "C-unwind" fn(_, _, _, _, _, _, _));
            for (selector, method, types) in [
                (
                    sel!(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:),
                    alert,
                    FOUR_ARGUMENTS,
                ),
                (
                    sel!(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:),
                    confirm,
                    FOUR_ARGUMENTS,
                ),
                (
                    sel!(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:),
                    prompt,
                    FIVE_ARGUMENTS,
                ),
            ] {
                // A delegate that answers already (a later wry) keeps its own method.
                objc2::ffi::class_addMethod(class, selector, method, types.as_ptr());
            }
        });
        // WebKit notes which methods a delegate has when it is set, so it is set again.
        let _: () = msg_send![view, setUIDelegate: None::<&AnyObject>];
        let _: () = msg_send![view, setUIDelegate: &*delegate];
    }
}

extern "C-unwind" fn on_alert(
    _this: *mut AnyObject,
    _sel: Sel,
    view: *mut AnyObject,
    message: *mut NSString,
    frame: *mut AnyObject,
    done: *mut Alerted,
) {
    // SAFETY: WebKit calls on the main thread with live objects and a block that takes nothing.
    unsafe {
        let done = (*done).copy();
        ask(view, message, frame, Question::Alert, move |_| {
            done.call(())
        });
    }
}

extern "C-unwind" fn on_confirm(
    _this: *mut AnyObject,
    _sel: Sel,
    view: *mut AnyObject,
    message: *mut NSString,
    frame: *mut AnyObject,
    done: *mut Confirmed,
) {
    // SAFETY: as in `on_alert`; this block takes a boolean.
    unsafe {
        let done = (*done).copy();
        ask(view, message, frame, Question::Confirm, move |answer| {
            done.call((Bool::new(answer.is_some()),));
        });
    }
}

extern "C-unwind" fn on_prompt(
    _this: *mut AnyObject,
    _sel: Sel,
    view: *mut AnyObject,
    message: *mut NSString,
    suggested: *mut NSString,
    frame: *mut AnyObject,
    done: *mut Prompted,
) {
    // SAFETY: as in `on_alert`; this block takes a string or nil, alive during the call.
    unsafe {
        let done = (*done).copy();
        let question = Question::Prompt(Retained::retain(suggested));
        ask(view, message, frame, question, move |answer| {
            let text = answer.as_deref().map_or(std::ptr::null_mut(), |text| {
                (text as *const NSString).cast_mut()
            });
            done.call((text,));
        });
    }
}

/// Shows the dialog as a sheet on the page's window and gives `done` the answer, exactly once. A
/// page that is out of sight, or whose window already shows a sheet, is refused, as on mobile.
///
/// # Safety
/// The pointers are live objects from WebKit, and this runs on the main thread.
unsafe fn ask(
    view: *mut AnyObject,
    message: *mut NSString,
    frame: *mut AnyObject,
    question: Question,
    done: impl FnOnce(Answer) + 'static,
) {
    // SAFETY: AppKit calls on the main thread with the selectors' documented types. The sheet's
    // block keeps the alert and its field alive until it ran.
    unsafe {
        let window: Option<Retained<AnyObject>> = msg_send![view, window];
        let hidden: bool = msg_send![view, isHiddenOrHasHiddenAncestor];
        let Some(window) = window.filter(|_| !hidden) else {
            return done(None);
        };
        let busy: *mut AnyObject = msg_send![&*window, attachedSheet];
        if !busy.is_null() {
            return done(None);
        }
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&*alert, setMessageText: &*host_of(view, frame)];
        if !message.is_null() {
            let _: () = msg_send![&*alert, setInformativeText: message];
        }
        let _: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*button("OK")];
        if !matches!(question, Question::Alert) {
            let cancel: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*button("Cancel")];
            // AppKit gives Escape only to a button titled "Cancel" in English.
            let _: () = msg_send![cancel, setKeyEquivalent: &*NSString::from_str("\u{1b}")];
        }
        let field: Option<Retained<AnyObject>> = match &question {
            Question::Prompt(suggested) => {
                let text = suggested.clone().unwrap_or_default();
                let field: Retained<AnyObject> =
                    msg_send![class!(NSTextField), textFieldWithString: &*text];
                let size = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(260.0, 24.0));
                let _: () = msg_send![&*field, setFrame: size];
                let _: () = msg_send![&*alert, setAccessoryView: &*field];
                let panel: Retained<AnyObject> = msg_send![&*alert, window];
                let _: () = msg_send![&*panel, setInitialFirstResponder: &*field];
                Some(field)
            }
            _ => None,
        };
        let done = RefCell::new(Some(done));
        let shown = alert.clone();
        let answered = RcBlock::new(move |response: isize| {
            let _ = &shown;
            let answer = (response == FIRST_BUTTON).then(|| {
                field
                    .as_ref()
                    .map_or_else(NSString::new, |field| msg_send![&**field, stringValue])
            });
            if let Some(done) = done.borrow_mut().take() {
                done(answer);
            }
        });
        let _: () =
            msg_send![&*alert, beginSheetModalForWindow: &*window, completionHandler: &*answered];
    }
}

/// The site that asks, so a page cannot pass its words off as the app's: the frame's own host, or
/// the page's when the frame has none.
///
/// # Safety
/// `view` and `frame` are live objects from WebKit.
unsafe fn host_of(view: *mut AnyObject, frame: *mut AnyObject) -> Retained<NSString> {
    // SAFETY: property reads on the main thread; `host` of a nil URL is nil.
    unsafe {
        let origin: Option<Retained<AnyObject>> = msg_send![frame, securityOrigin];
        let asking: Option<Retained<NSString>> =
            origin.and_then(|origin| msg_send![&*origin, host]);
        if let Some(host) = asking.filter(|host| host.length() > 0) {
            return host;
        }
        let url: Option<Retained<AnyObject>> = msg_send![view, URL];
        let host: Option<Retained<NSString>> = url.and_then(|url| msg_send![&*url, host]);
        host.unwrap_or_default()
    }
}

/// The system's own word for a button, in the app's language.
fn button(name: &str) -> Retained<NSString> {
    let name = NSString::from_str(name);
    // SAFETY: a lookup in AppKit's strings, which answers `value` when it has none.
    unsafe {
        let bundle: Retained<AnyObject> =
            msg_send![class!(NSBundle), bundleForClass: class!(NSAlert)];
        msg_send![
            &*bundle,
            localizedStringForKey: &*name,
            value: &*name,
            table: &*NSString::from_str("Common")
        ]
    }
}
