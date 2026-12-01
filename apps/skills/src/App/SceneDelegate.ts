import { UIWindow } from 'uikit-lit'
import { Skills } from '../lib/skills'
import { HostBridge } from './HostBridge'
import { SkillsSplitViewController } from './SkillsSplitViewController'

/**
 * The scene's delegate. This page is the scene's screen: the window is a `<ui-window>` in `<body>` with no device, so
 * it fills the frame the host gives the app (uikit-lit's page window). Its appearance is the host's.
 */
export class SceneDelegate {
  window: UIWindow | null = null
  readonly skills = new Skills(HostBridge.rpc, HostBridge.events)

  /** scene(_:willConnectTo:options:) */
  sceneWillConnect(): void {
    const window = new UIWindow()
    // The host's theme is the window's user interface style (the page does not follow the OS on its own).
    window.userInterfaceStyle = HostBridge.userInterfaceStyle
    HostBridge.onContextChange(() => {
      window.userInterfaceStyle = HostBridge.userInterfaceStyle
    })
    // A touch screen the size of a phone is a phone; anything else is the iPad idiom (a window on a desktop or tablet).
    window.userInterfaceIdiom = SceneDelegate.isPhone() ? 'phone' : 'pad'
    window.showsStatusBar = false
    const root = new SkillsSplitViewController(this.skills)
    window.append(root)
    document.body.append(window)
    this.window = window
    void this.skills.load()
    this.skills.listen()
  }

  private static isPhone(): boolean {
    return matchMedia('(pointer: coarse)').matches && Math.min(screen.width, screen.height) < 500
  }
}
