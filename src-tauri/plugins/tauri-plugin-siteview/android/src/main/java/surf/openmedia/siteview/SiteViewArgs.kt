package surf.openmedia.siteview

import app.tauri.annotation.InvokeArg
import app.tauri.plugin.Channel

/**
 * The payloads the plugin's commands take. The names match the Rust models in
 * `src/models.rs`, which are camelCase on the wire.
 */

@InvokeArg
class RectArgs {
    var x: Double = 0.0
    var y: Double = 0.0
    var width: Double = 0.0
    var height: Double = 0.0
}

@InvokeArg
class RuleListArgs {
    var id: String = ""
    var path: String = ""
}

@InvokeArg
class SitePermissionArgs {
    var site: String = ""
    var kind: String = ""
    var allowed: Boolean = false
}

@InvokeArg
class OpenArgs {
    var session: String = ""
    var profile: String = ""
    var store: String? = null
    var url: String = ""
    var rect: RectArgs? = null
    var documentStartScript: String? = null
    var adBlockScriptlet: String? = null
    var adBlockEnabled: Boolean = false
    var blockPopups: Boolean = true
    var askBeforeHttp: Boolean = false
    var adBlockGloballyEnabled: Boolean = false
    var adBlockDisabledSites: List<String> = emptyList()
    var androidContentRuleLists: List<RuleListArgs>? = null
    var contentRuleLists: List<RuleListArgs>? = null
    var elementHiding: Boolean = true
    var background: Boolean = false
    var pageZoom: Int = 100
    var onEvent: Channel? = null
    var sitePermissions: List<SitePermissionArgs> = emptyList()
}

@InvokeArg
class AllowHttpArgs {
    var session: String = ""
    var url: String = ""
}

@InvokeArg
class SetHttpWarningsArgs {
    var enabled: Boolean = false
}

@InvokeArg
class SessionArgs {
    var session: String = ""
}

@InvokeArg
class SetSitePermissionArgs {
    var profile: String = ""
    var site: String = ""
    var kind: String = ""
    var allowed: Boolean? = null
}

@InvokeArg
class BackgroundArgs {
    var session: String = ""
    var profile: String = ""
    var url: String = ""
    var timeoutMs: Int = 0
}

@InvokeArg
class BackgroundEvaluateArgs {
    var session: String = ""
    var script: String = ""
    var pageWorld: Boolean = false
}

@InvokeArg
class NotifyArgs {
    var session: String = ""
    var title: String = ""
    var body: String = ""
}

@InvokeArg
class SetRectArgs {
    var rect: RectArgs = RectArgs()
}

@InvokeArg
class SetInteractiveRegionsArgs {
    var regions: List<RectArgs> = emptyList()
}

@InvokeArg
class SetCoveredArgs {
    var covered: Boolean = false
}

@InvokeArg
class NavigateArgs {
    var url: String = ""
}

@InvokeArg
class SetColorSchemeArgs {
    var scheme: String = "system"
}

@InvokeArg
class FetchFaviconArgs {
    var url: String = ""
}

@InvokeArg
class SetContentRuleListsArgs {
    var enabled: Boolean = false
    var lists: List<RuleListArgs> = emptyList()
    var variants: List<RuleListArgs> = emptyList()
    var disabledSites: List<String> = emptyList()
}

@InvokeArg
class SetPageZoomArgs {
    var percent: Int = 100
}

@InvokeArg
class SetDocumentStartScriptArgs {
    var script: String = ""
}

@InvokeArg
class SetBlockedArgs {
    var session: String = ""
    var blocked: Boolean = false
}

@InvokeArg
class SetBackgroundMediaArgs {
    var sites: List<String> = emptyList()
}

@InvokeArg
class AuthenticateArgs {
    var reason: String = ""
}

@InvokeArg
class EvaluateArgs {
    var script: String = ""

    /** Android has one JavaScript world, so every script already runs in the page's own. */
    var pageWorld: Boolean = false
}

@InvokeArg
class SampleColorArgs {
    var x: Double = 0.0
    var y: Double = 0.0
}

@InvokeArg
class SecretArgs {
    var op: String = ""
    var id: String = ""
    var value: String? = null
}

@InvokeArg
class SetDesktopSitesArgs {
    var sites: List<String> = emptyList()
}

@InvokeArg
class ShareArgs {
    var url: String = ""
    var title: String? = null
}

@InvokeArg
class CapturePageArgs {
    var mode: String = "visible"
    var path: String = ""
}

@InvokeArg
class ShareFileArgs {
    var path: String = ""
}

@InvokeArg
class ClearSiteDataArgs {
    var site: String = ""
    var stores: List<String> = emptyList()
}

@InvokeArg
class RemoveProfileArgs {
    var profile: String = ""
}
@InvokeArg
class RemoveStoreArgs {
    var profile: String = ""
    var store: String = ""
}

@InvokeArg
class ForgetProfileDataArgs {
    var profile: String = ""
    var keepSites: List<String> = emptyList()
    var knownSites: List<String> = emptyList()
    var stores: List<String> = emptyList()
}
