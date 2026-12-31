// Changed by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import UIKit
import Flutter
import AVFoundation
import LocalAuthentication

@main
@objc class AppDelegate: FlutterAppDelegate {
  private let lock = SoniLock()

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    do {
      // Mix remote audio with other apps while still respecting silent mode.
      try AVAudioSession.sharedInstance().setCategory(.ambient)
    } catch {
      NSLog("Failed to configure audio mixing: %@", error.localizedDescription)
    }
    dummyMethodToEnforceBundling();
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  // With the UIScene life cycle, the FlutterViewController only exists once the scene
  // connects, and FlutterAppDelegate reaches its engine through `window`.
  func sceneWillConnect(window: UIWindow?) {
    self.window = window
    GeneratedPluginRegistrant.register(with: self)
    if let page = window?.rootViewController as? FlutterViewController {
      lock.listen(page.binaryMessenger)
    }
    _ = super.application(UIApplication.shared, didFinishLaunchingWithOptions: [:])
  }

  public func dummyMethodToEnforceBundling() {
    dummy_method_to_enforce_bundling();
    session_get_rgba(nil, 0);
  }
}

/// Asks for the face, the finger or the code of this iPhone. The system does all
/// of it, the app only hears yes or no. The pages for it are in soni_lock.dart.
final class SoniLock {
  // A question ends when nobody holds it any more.
  private var question: LAContext?

  func listen(_ messenger: FlutterBinaryMessenger) {
    FlutterMethodChannel(name: "soni_lock", binaryMessenger: messenger)
      .setMethodCallHandler { [weak self] call, result in
        switch call.method {
        case "ready":
          result(LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil))
        case "ask":
          self?.ask(call.arguments as? String ?? "Open Soni Desktop", result)
        case "settings":
          if let address = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(address)
          }
          result(true)
        default:
          result(FlutterMethodNotImplemented)
        }
      }
  }

  private func ask(_ words: String, _ result: @escaping FlutterResult) {
    question?.invalidate()
    let next = LAContext()
    question = next
    next.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: words) { good, _ in
      DispatchQueue.main.async { result(good) }
    }
  }
}
