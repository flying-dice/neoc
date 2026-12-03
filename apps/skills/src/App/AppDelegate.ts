import { SceneDelegate } from './SceneDelegate'

/**
 * The app delegate. UIKit's `@main` creates it and asks it for each new scene's configuration; this page has one scene,
 * which `main()` connects (as `examples/projects/web` in uikit-lit does).
 */
export class AppDelegate {
  private static shared: AppDelegate | null = null
  /** The scene delegates, kept alive for their scenes as UIKit keeps them. */
  private readonly sceneDelegates: SceneDelegate[] = []

  /** application(_:configurationForConnecting:options:) */
  configurationForConnecting(): { name: string; delegateClass: typeof SceneDelegate } {
    return { name: 'Default Configuration', delegateClass: SceneDelegate }
  }

  static main(): SceneDelegate {
    const app = (AppDelegate.shared ??= new AppDelegate())
    const configuration = app.configurationForConnecting()
    const sceneDelegate = new configuration.delegateClass()
    app.sceneDelegates.push(sceneDelegate)
    sceneDelegate.sceneWillConnect()
    return sceneDelegate
  }
}
