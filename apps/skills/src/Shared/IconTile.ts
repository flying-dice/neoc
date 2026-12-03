import {
  CGRectMake,
  UIBezierPath,
  UIColor,
  UIGraphicsImageRenderer,
  UIGraphicsImageRendererFormat,
  UIImage,
  UIImageAsset,
  UIImageSymbolConfiguration,
  UITraitCollection
} from 'uikit-lit'
import { tileIndex } from '../lib/skill'

/**
 * A skill's tile (`IconTile.swift`): a 29 pt rounded square (radius 6.5) in one of nine system colours, picked from
 * the skill's name, with a 15 pt semibold `doc.text.fill` in white or black, whichever has the higher contrast on that
 * fill. Drawn once per colour and appearance with `UIGraphicsImageRenderer`, registered on one `UIImageAsset`.
 */
export abstract class IconTile {
  static readonly palette: UIColor[] = [
    UIColor.systemIndigo,
    UIColor.systemPurple,
    UIColor.systemPink,
    UIColor.systemOrange,
    UIColor.systemGreen,
    UIColor.systemTeal,
    UIColor.systemBrown,
    UIColor.systemMint,
    UIColor.systemCyan
  ]
  static readonly side = 29
  private static cache = new Map<number, UIImage>()

  static image(name: string, symbol = 'doc.text.fill'): UIImage {
    const i = tileIndex(name)
    const cached = IconTile.cache.get(i)
    if (cached) return cached
    const asset = new UIImageAsset()
    for (const style of ['light', 'dark'] as const) {
      const traits = new UITraitCollection((t) => {
        t.userInterfaceStyle = style
        t.displayScale = 3
      })
      const fill = UIColor.css(IconTile.palette[i]!.resolvedColor(traits))
      const glyph = IconTile.contrast(UIColor.white, fill) >= IconTile.contrast(UIColor.black, fill) ? UIColor.white : UIColor.black
      const format = new UIGraphicsImageRendererFormat(traits)
      const side = IconTile.side
      const image = new UIGraphicsImageRenderer({ bounds: CGRectMake(0, 0, side, side), format }).image(() => {
        fill.setFill()
        new UIBezierPath({ roundedRect: CGRectMake(0, 0, side, side), cornerRadius: 6.5 }).fill()
        const sym = UIImage.systemImage(symbol, UIImageSymbolConfiguration.withPointSize(15, 'semibold')).withTintColor(glyph, 'alwaysOriginal')
        sym.draw(CGRectMake((side - sym.size.width) / 2, (side - sym.size.height) / 2, sym.size.width, sym.size.height))
      })
      asset.register(image, traits)
    }
    const out = asset.image(UITraitCollection.current)
    IconTile.cache.set(i, out)
    return out
  }

  /** A resolved colour's red, green and blue, 0–1 (`getRed(_:green:blue:alpha:)`, which the kit's UIColor lacks). */
  private static components(css: string): [number, number, number] {
    const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(css)
    if (hex) return [parseInt(hex[1]!, 16) / 255, parseInt(hex[2]!, 16) / 255, parseInt(hex[3]!, 16) / 255]
    const rgb = /rgba?\(([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)/.exec(css)
    return rgb ? [Number(rgb[1]) / 255, Number(rgb[2]) / 255, Number(rgb[3]) / 255] : [0, 0, 0]
  }

  /** WCAG contrast of two colours. */
  static contrast(a: UIColor, b: UIColor): number {
    const lum = (c: UIColor): number => {
      const [red, green, blue] = IconTile.components(c.resolvedColor())
      const f = (x: number) => (x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4)
      return 0.2126 * f(red) + 0.7152 * f(green) + 0.0722 * f(blue)
    }
    const [l1, l2] = [lum(a), lum(b)]
    return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05)
  }
}
