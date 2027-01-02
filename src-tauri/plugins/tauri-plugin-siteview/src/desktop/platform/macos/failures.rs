//! A page that does not open on macOS. WKWebView draws nothing for a load that fails and wry's
//! navigation delegate does not report it, so the delegate method is added to wry's class.

use std::{ffi::c_void, mem::transmute, sync::Once};

use block2::{Block, RcBlock};
use objc2::{
    ffi::{OBJC_ASSOCIATION_RETAIN_NONATOMIC, objc_getAssociatedObject, objc_setAssociatedObject},
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel,
};
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::WKWebView;

use crate::FailureReason;

/// The type encoding of the delegate method: self, selector, view, navigation and error.
const THREE_ARGUMENTS: &std::ffi::CStr = c"v@:@@@";

type Report = Block<dyn Fn(*mut NSError)>;

static ADDED: Once = Once::new();
/// Its address is the key the report is kept under on each view.
static REPORT: u8 = 0;

fn key() -> *const c_void {
    std::ptr::from_ref(&REPORT).cast()
}

/// Calls `failed` on the main thread with each address `view` could not load. Call it on the main
/// thread for each page.
pub fn watch(view: &WKWebView, failed: impl Fn(String, FailureReason) + 'static) {
    let report = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: WebKit passes a live error to the delegate, which passes it straight on.
        let Some(error) = (unsafe { error.as_ref() }) else {
            return;
        };
        let Some(reason) = reason_of(&error.domain().to_string(), error.code()) else {
            return;
        };
        if let Some(url) = failing_url(error) {
            failed(url, reason);
        }
    });
    // SAFETY: the view and wry's delegate are live objects; the view keeps the block until it is
    // released, and the method added has the signature WebKit calls it with.
    unsafe {
        let object = std::ptr::from_ref(view).cast_mut().cast::<AnyObject>();
        objc_setAssociatedObject(
            object,
            key(),
            std::ptr::from_ref::<Report>(&report)
                .cast_mut()
                .cast::<AnyObject>(),
            OBJC_ASSOCIATION_RETAIN_NONATOMIC,
        );
        let delegate: Option<Retained<AnyObject>> = msg_send![view, navigationDelegate];
        let Some(delegate) = delegate else {
            return;
        };
        ADDED.call_once(|| {
            let class = (delegate.class() as *const AnyClass).cast_mut();
            let method: Imp = transmute(on_failure as extern "C-unwind" fn(_, _, _, _, _));
            // A delegate that reports failures already (a later wry) keeps its own method.
            objc2::ffi::class_addMethod(
                class,
                sel!(webView:didFailProvisionalNavigation:withError:),
                method,
                THREE_ARGUMENTS.as_ptr(),
            );
        });
        // WebKit notes which methods a delegate has when it is set, so it is set again.
        let _: () = msg_send![view, setNavigationDelegate: None::<&AnyObject>];
        let _: () = msg_send![view, setNavigationDelegate: &*delegate];
    }
}

extern "C-unwind" fn on_failure(
    _this: *mut AnyObject,
    _sel: Sel,
    view: *mut AnyObject,
    _navigation: *mut AnyObject,
    error: *mut NSError,
) {
    // SAFETY: WebKit calls on the main thread with live objects. A view without a report (a popup
    // window shares the class) has no associated object.
    unsafe {
        if let Some(report) = objc_getAssociatedObject(view, key())
            .cast::<Report>()
            .as_ref()
        {
            report.call((error,));
        }
    }
}

fn failing_url(error: &NSError) -> Option<String> {
    let key = NSString::from_str("NSErrorFailingURLKey");
    // SAFETY: plain reads of the error's dictionary; the value under this key is an `NSURL`, or
    // there is none.
    let url: Option<Retained<NSString>> = unsafe {
        let info: Option<Retained<AnyObject>> = msg_send![error, userInfo];
        let url: Option<Retained<AnyObject>> =
            info.and_then(|info| msg_send![&*info, objectForKey: &*key]);
        url.and_then(|url| msg_send![&*url, absoluteString])
    };
    url.map(|url| url.to_string())
}

/// What a navigation error means for the reader, or `None` when nothing went wrong: a load the app
/// or the reader cancelled (-999), and one WebKit handed to its media player (204) or to a download
/// (102).
fn reason_of(domain: &str, code: isize) -> Option<FailureReason> {
    match (domain, code) {
        ("NSURLErrorDomain", -999) | ("WebKitErrorDomain", 102 | 204) => None,
        ("NSURLErrorDomain", -1009) => Some(FailureReason::Offline),
        ("NSURLErrorDomain", -1001) => Some(FailureReason::TimedOut),
        ("NSURLErrorDomain", -1005 | -1004) => Some(FailureReason::ConnectionReset),
        ("NSURLErrorDomain", -1206..=-1200) => Some(FailureReason::SecureConnectionFailed),
        _ => Some(FailureReason::CannotFindServer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_or_handed_over_load_is_not_a_failure() {
        assert_eq!(reason_of("NSURLErrorDomain", -999), None);
        assert_eq!(reason_of("WebKitErrorDomain", 102), None);
        assert_eq!(
            reason_of("NSURLErrorDomain", -1005),
            Some(FailureReason::ConnectionReset)
        );
        assert_eq!(
            reason_of("NSURLErrorDomain", -1202),
            Some(FailureReason::SecureConnectionFailed)
        );
    }
}
