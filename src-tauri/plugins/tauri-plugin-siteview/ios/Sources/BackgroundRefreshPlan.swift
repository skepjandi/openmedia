import Foundation

/// What to ask the OS for after the app reports how often collectors are due. Pure rules, no
/// BackgroundTasks, so they are checked by `scripts/test-domain-scope.sh` on any Mac.
enum BackgroundRefreshPlan: Equatable {
  case cancel
  /// Not before this many seconds from now. iOS treats it as a delay, not a timetable.
  case schedule(after: TimeInterval)

  /// iOS gives no guarantee and never wakes the app more often than it likes, so the floor is the
  /// same 15 minutes as on Android.
  static let minimumMinutes = 15

  static func decide(minutes: Int?) -> BackgroundRefreshPlan {
    guard let minutes, minutes > 0 else { return .cancel }
    return .schedule(after: TimeInterval(max(minutes, minimumMinutes) * 60))
  }

  /// Seconds the app works in one granted slice: a few requests, well inside what iOS allows.
  static let budgetSeconds = 20
}

/// Holds a task the OS handed over until the shell can run it, and makes sure it runs and is
/// finished once.
final class BackgroundRefreshGate<Task> {
  private(set) var pending: Task?
  private var ready = false
  private var started = false

  /// A task arrived. Returns it when the shell is ready to run it now; otherwise keeps it.
  func arrive(_ task: Task) -> Task? {
    pending = task
    started = ready
    return ready ? task : nil
  }

  /// The shell attached. Returns a task that arrived before it could be handled, once.
  func becomeReady() -> Task? {
    ready = true
    guard let task = pending, !started else { return nil }
    started = true
    return task
  }

  /// Ends the current task exactly once: nil when there is nothing to finish.
  func finish() -> Task? {
    defer {
      pending = nil
      started = false
    }
    return pending
  }
}
