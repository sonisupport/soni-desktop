// Changed by Soni Interiors, December 2026. GNU AGPL v3, see the file LICENCE.
import UIKit

class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?
  private var cover: UIView?

  func scene(
    _ scene: UIScene,
    willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    // Nothing from outside opens a computer: links are not passed on.
    (UIApplication.shared.delegate as? AppDelegate)?.sceneWillConnect(window: window)
  }

  // The list of open apps shows a red page, not somebody's computer.
  func sceneDidEnterBackground(_ scene: UIScene) {
    guard cover == nil, let window = window else { return }
    let page = UIView(frame: window.bounds)
    page.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    page.backgroundColor = UIColor(red: 168 / 255, green: 12 / 255, blue: 12 / 255, alpha: 1)
    window.addSubview(page)
    cover = page
  }

  func sceneWillEnterForeground(_ scene: UIScene) {
    cover?.removeFromSuperview()
    cover = nil
  }
}
