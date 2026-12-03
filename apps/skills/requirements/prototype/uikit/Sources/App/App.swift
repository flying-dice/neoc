import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, configurationForConnecting connectingSceneSession: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let c = UISceneConfiguration(name: nil, sessionRole: connectingSceneSession.role)
        c.delegateClass = SceneDelegate.self
        return c
    }
}

/// Development launch arguments, so every design state is reachable without driving the UI:
///   -state <name>            one of `designStates` (SkillsEngine.swift); default: main
///   -script <tokens>         a raw `SkillsModel.apply(script:)` script instead of a named state
///   -orientation landscape   ask the scene for landscape before the capture
/// The environment variable SKILLS_DUMP (set with SIMCTL_CHILD_SKILLS_DUMP) names a file: once the state has settled
/// the app writes the layout dump there, then `<file>.ready`, which tells the capture script to take the screenshot.
enum LaunchOptions {
    static var stateName: String { UserDefaults.standard.string(forKey: "state") ?? "main" }
    static var script: String {
        if let s = UserDefaults.standard.string(forKey: "script") { return s }
        return designStates[stateName] ?? designStates["main"]!
    }
    static var landscape: Bool { UserDefaults.standard.string(forKey: "orientation") == "landscape" }
    static var dumpPath: String? { ProcessInfo.processInfo.environment["SKILLS_DUMP"] }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options connectionOptions: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let model = SkillsModel()
        model.pasteboard = { UIPasteboard.general.string = $0 }
        model.apply(script: LaunchOptions.script)
        let window = UIWindow(windowScene: windowScene)
        let root = RootSplitViewController(model: model)
        window.rootViewController = root
        window.makeKeyAndVisible()
        self.window = window
        // Every state asks for its orientation, so one left landscape by the last launch does not carry over.
        windowScene.requestGeometryUpdate(.iOS(interfaceOrientations: LaunchOptions.landscape ? .landscapeRight : .portrait)) { error in
            print("SKILLS orientation refused: \(error)")
        }
        // Let the split view settle into its columns, then open whatever the state presents, then dump.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.0) {
            root.presentPendingState {
                DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) {
                    guard let path = LaunchOptions.dumpPath else { return }
                    LayoutDump.write(scene: windowScene, state: LaunchOptions.stateName, to: path)
                    FileManager.default.createFile(atPath: path + ".ready", contents: Data())
                    print("SKILLS ready \(LaunchOptions.stateName)")
                }
            }
        }
    }
}
