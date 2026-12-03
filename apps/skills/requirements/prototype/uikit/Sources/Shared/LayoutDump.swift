import UIKit

/// A machine-readable layout of the screen, written next to each design image so a web build can be compared on anchors
/// (frames of labels, symbols and controls, their fonts and resolved colours) as well as pixels. Frames are in screen
/// points. Views that are hidden, transparent, off screen or carry nothing visible (and have no visible descendants) are
/// left out; the rest keep their nesting and UIKit class names. Public API only (unlike the kit's probe dump).
@MainActor
enum LayoutDump {
    static func r(_ v: CGFloat) -> Double { v.isFinite ? (Double(v) * 100).rounded() / 100 : 0 }
    static func rect(_ f: CGRect) -> [Double] { [r(f.minX), r(f.minY), r(f.width), r(f.height)] }

    static func hex(_ c: UIColor?, _ traits: UITraitCollection) -> String? {
        guard let c else { return nil }
        var red: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        guard c.resolvedColor(with: traits).getRed(&red, green: &g, blue: &b, alpha: &a) else { return nil }
        let k = { (x: CGFloat) in Int((min(1, max(0, x)) * 255).rounded()) }
        return String(format: "#%02X%02X%02X%02X", k(red), k(g), k(b), k(a))
    }
    static func font(_ f: UIFont) -> [String: Any] {
        var d: [String: Any] = ["name": f.fontName, "size": r(f.pointSize), "lineHeight": r(f.lineHeight)]
        if let t = f.fontDescriptor.object(forKey: .traits) as? [UIFontDescriptor.TraitKey: Any], let w = t[.weight] as? NSNumber {
            d["weight"] = r(CGFloat(w.doubleValue))
        }
        if let s = f.fontDescriptor.object(forKey: .textStyle) as? String { d["textStyle"] = s }
        return d
    }
    static func symbolName(_ img: UIImage) -> String? {
        // A symbol image's description carries "symbol(system: name)".
        let d = img.description
        guard img.isSymbolImage, let a = d.range(of: "symbol(system: "), let b = d[a.upperBound...].firstIndex(of: ")") else { return nil }
        return String(d[a.upperBound..<b])
    }

    static func node(_ v: UIView, screen: CGRect) -> [String: Any]? {
        if v.isHidden || v.alpha < 0.01 { return nil }
        let frame = v.convert(v.bounds, to: nil)
        let visible = frame.intersects(screen) || v.clipsToBounds == false
        var d: [String: Any] = ["class": NSStringFromClass(type(of: v)), "frame": rect(frame)]
        var content = false
        let t = v.traitCollection
        if v.alpha < 1 { d["alpha"] = r(v.alpha) }
        if let bg = v.backgroundColor, let h = hex(bg, t), !h.hasSuffix("00") { d["backgroundColor"] = h; content = true }
        if v.layer.cornerRadius > 0 { d["cornerRadius"] = r(v.layer.cornerRadius) }
        if let l = v as? UILabel, let text = l.text, !text.isEmpty {
            var info: [String: Any] = ["text": String(text.prefix(400)), "font": font(l.font), "lines": l.numberOfLines]
            info["color"] = hex(l.textColor, t)
            if let at = l.attributedText, at.length > 0, let f = at.attribute(.font, at: 0, effectiveRange: nil) as? UIFont { info["font"] = font(f) }
            d["label"] = info; content = true
        }
        if let iv = v as? UIImageView, let img = iv.image {
            var info: [String: Any] = ["size": [r(img.size.width), r(img.size.height)]]
            if let s = symbolName(img) { info["symbol"] = s; info["tint"] = hex(iv.tintColor, t) }
            d["image"] = info; content = true
        }
        if let tf = v as? UITextField {
            d["textField"] = ["text": tf.text ?? "", "placeholder": tf.placeholder ?? "", "font": tf.font.map { font($0) } as Any,
                              "color": hex(tf.textColor, t) as Any]
            content = true
        }
        if let tv = v as? UITextView {
            d["textView"] = ["text": String((tv.text ?? "").prefix(400)), "font": tv.font.map { font($0) } as Any, "editable": tv.isEditable,
                             "textContainerInset": [r(tv.textContainerInset.top), r(tv.textContainerInset.left), r(tv.textContainerInset.bottom), r(tv.textContainerInset.right)]]
            content = true
        }
        if let sc = v as? UISegmentedControl {
            d["segmented"] = ["segments": (0..<sc.numberOfSegments).map { sc.titleForSegment(at: $0) ?? "" }, "selected": sc.selectedSegmentIndex]
            content = true
        }
        if let c = v as? UIControl { d["enabled"] = c.isEnabled; if c.isSelected { d["selected"] = true } }
        if let cell = v as? UICollectionViewCell, cell.isSelected { d["selected"] = true }
        if v.isAccessibilityElement, let a = v.accessibilityLabel, !a.isEmpty { d["accessibilityLabel"] = a }
        let kids = v.subviews.compactMap { node($0, screen: screen) }
        if !kids.isEmpty { d["subviews"] = kids }
        if !visible { return nil }
        return (content || !kids.isEmpty) ? d : nil
    }

    static func write(scene: UIWindowScene, state: String, to path: String) {
        let screen = scene.screen.bounds
        let style = scene.traitCollection.userInterfaceStyle == .dark ? "dark" : "light"
        let windows = scene.windows.filter { !$0.isHidden }.compactMap { w -> [String: Any]? in
            guard var n = node(w, screen: screen) else { return nil }
            n["windowLevel"] = r(w.windowLevel.rawValue)
            return n
        }
        let doc: [String: Any] = [
            "state": state, "appearance": style, "device": UIDevice.current.model, "model": deviceName(),
            "systemVersion": UIDevice.current.systemVersion, "screen": [r(screen.width), r(screen.height)],
            "scale": r(scene.screen.scale), "orientation": scene.effectiveGeometry.interfaceOrientation.isLandscape ? "landscape" : "portrait",
            "horizontalSizeClass": scene.traitCollection.horizontalSizeClass == .compact ? "compact" : "regular",
            "windows": windows,
        ]
        if let data = try? JSONSerialization.data(withJSONObject: doc, options: [.sortedKeys]) {
            FileManager.default.createFile(atPath: path, contents: data)
        }
    }
    static func deviceName() -> String { ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] ?? UIDevice.current.name }
}
