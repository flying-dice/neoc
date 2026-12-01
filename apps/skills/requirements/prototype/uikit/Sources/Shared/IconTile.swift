import UIKit

/// A skill's coloured tile, as Settings draws its row icons: a 29 pt rounded square in a system colour with a glyph.
/// The glyph is white or black, whichever holds the higher contrast on that colour in that appearance (3:1 for a
/// graphic). Blue is left out because it is the selection colour.
enum IconTile {
    static let palette: [UIColor] = [.systemIndigo, .systemPurple, .systemPink, .systemOrange, .systemGreen, .systemTeal,
                                     .systemBrown, .systemMint, .systemCyan]
    static let side: CGFloat = 29
    private static var cache: [Int: UIImage] = [:]

    static func image(for name: String, symbol: String = "doc.text.fill") -> UIImage {
        let i = tileIndex(name)
        if let c = cache[i] { return c }
        let asset = UIImageAsset()
        for style in [UIUserInterfaceStyle.light, .dark] {
            let traits = UITraitCollection(userInterfaceStyle: style)
            let fill = palette[i].resolvedColor(with: traits)
            let glyph = contrast(.white, fill) >= contrast(.black, fill) ? UIColor.white : UIColor.black
            let format = UIGraphicsImageRendererFormat(for: traits.modifyingTraits { $0.displayScale = 3 })
            let img = UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).image { _ in
                fill.setFill()
                UIBezierPath(roundedRect: CGRect(x: 0, y: 0, width: side, height: side), cornerRadius: 6.5).fill()
                let cfg = UIImage.SymbolConfiguration(pointSize: 15, weight: .semibold)
                if let sym = UIImage(systemName: symbol, withConfiguration: cfg)?.withTintColor(glyph, renderingMode: .alwaysOriginal) {
                    sym.draw(in: CGRect(x: (side - sym.size.width) / 2, y: (side - sym.size.height) / 2, width: sym.size.width, height: sym.size.height))
                }
            }
            asset.register(img, with: traits)
        }
        let out = asset.image(with: .current)
        cache[i] = out
        return out
    }

    /// WCAG contrast of two opaque colours.
    static func contrast(_ a: UIColor, _ b: UIColor) -> CGFloat {
        func lum(_ c: UIColor) -> CGFloat {
            var r: CGFloat = 0, g: CGFloat = 0, bl: CGFloat = 0, al: CGFloat = 0
            c.getRed(&r, green: &g, blue: &bl, alpha: &al)
            func f(_ x: CGFloat) -> CGFloat { x <= 0.03928 ? x / 12.92 : pow((x + 0.055) / 1.055, 2.4) }
            return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(bl)
        }
        let (l1, l2) = (lum(a), lum(b))
        return (max(l1, l2) + 0.05) / (min(l1, l2) + 0.05)
    }
}
