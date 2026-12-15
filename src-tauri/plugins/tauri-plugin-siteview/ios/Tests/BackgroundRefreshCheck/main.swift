import Foundation

// Standalone checks for BackgroundRefreshPlan.swift. Run with scripts/test-domain-scope.sh.

var failures = 0

func expect<T: Equatable>(_ actual: T, _ expected: T, _ name: String) {
  if actual != expected {
    print("FAIL \(name): got \(actual), expected \(expected)")
    failures += 1
  }
}

expect(BackgroundRefreshPlan.decide(minutes: nil), .cancel, "no eligible collector cancels")
expect(BackgroundRefreshPlan.decide(minutes: 0), .cancel, "zero cancels")
expect(BackgroundRefreshPlan.decide(minutes: 5), .schedule(after: 15 * 60), "below the floor")
expect(BackgroundRefreshPlan.decide(minutes: 15), .schedule(after: 15 * 60), "at the floor")
expect(BackgroundRefreshPlan.decide(minutes: 90), .schedule(after: 90 * 60), "above the floor")

let early = BackgroundRefreshGate<String>()
expect(early.arrive("task"), nil, "a task before the shell is held")
expect(early.becomeReady(), "task", "released once the shell is ready")
expect(early.becomeReady(), nil, "a second schedule call does not run it again")
expect(early.finish(), "task", "finished once")
expect(early.finish(), nil, "never finished twice")

let late = BackgroundRefreshGate<String>()
_ = late.becomeReady()
expect(late.arrive("next"), "next", "a task after the shell runs at once")
expect(late.finish(), "next", "finish returns the running task")
expect(late.finish(), nil, "and then nothing")

if failures > 0 {
  print("\(failures) failure(s)")
  exit(1)
}
print("background refresh plan: ok")
