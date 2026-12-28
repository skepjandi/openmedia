import SwiftRs
import Tauri
import UIKit

class SetIconArgs: Decodable {
  let name: String?
}

struct IconState: Encodable {
  let supported: Bool
  let name: String?
}

/// Each alternative is an `AppIcon-<name>.appiconset` in the asset catalog, listed in the build
/// setting `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`.
private let iconPrefix = "AppIcon-"

private func currentState() -> IconState {
  let application = UIApplication.shared
  let name = application.alternateIconName.flatMap { native -> String? in
    native.hasPrefix(iconPrefix) ? String(native.dropFirst(iconPrefix.count)) : nil
  }
  return IconState(supported: application.supportsAlternateIcons, name: name)
}

class AppIconPlugin: Plugin {
  @objc public func currentIcon(_ invoke: Invoke) throws {
    DispatchQueue.main.async {
      invoke.resolve(currentState())
    }
  }

  @objc public func setIcon(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SetIconArgs.self)
    DispatchQueue.main.async {
      let application = UIApplication.shared
      guard application.supportsAlternateIcons else {
        invoke.reject("the app icon cannot be changed here")
        return
      }
      let native = args.name.map { iconPrefix + $0 }
      if application.alternateIconName == native {
        invoke.resolve(currentState())
        return
      }
      application.setAlternateIconName(native) { error in
        if error == nil {
          invoke.resolve(currentState())
        } else {
          invoke.reject("could not change the app icon")
        }
      }
    }
  }
}

@_cdecl("init_plugin_app_icon")
public func initPlugin() -> Plugin {
  return AppIconPlugin()
}
