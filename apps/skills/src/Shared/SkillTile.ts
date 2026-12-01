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
 * A skill's tile (the design's `IconTile`): a rounded square in one of nine system colours, picked from the skill's
 * name so it never changes, with a `bolt.fill` glyph. Blue is left out (it is the selection colour). The glyph is white
 * or black, whichever holds the higher contrast on the tile (the design's rule, measured there). Drawn with
 * `UIGraphicsImageRenderer` once per colour, size and appearance, registered on one `UIImageAsset`.
 */
export abstract class SkillTile {
  /** The list row's tile: 30 pt (the rich row of the design), corner radius 6. */
  static readonly listSize = 30

  private static readonly colors: { color: UIColor; darkGlyph: boolean }[] = [
    { color: UIColor.systemOrange, darkGlyph: true },
    { color: UIColor.systemGreen, darkGlyph: true },
    { color: UIColor.systemIndigo, darkGlyph: false },
    { color: UIColor.systemPink, darkGlyph: false },
    { color: UIColor.systemTeal, darkGlyph: true },
    { color: UIColor.systemPurple, darkGlyph: false },
    { color: UIColor.systemRed, darkGlyph: false },
    { color: UIColor.systemYellow, darkGlyph: true },
    { color: UIColor.systemBrown, darkGlyph: false }
  ]
  private static cache = new Map<string, UIImage>()

  static image(name: string, size = SkillTile.listSize): UIImage {
    const index = tileIndex(name)
    const key = `${index}|${size}`
    const cached = SkillTile.cache.get(key)
    if (cached) return cached
    const asset = new UIImageAsset()
    for (const style of ['light', 'dark'] as const) {
      const traits = new UITraitCollection((traits) => {
        traits.userInterfaceStyle = style
        traits.displayScale = UITraitCollection.current.displayScale
      })
      asset.register(SkillTile.render(index, size, traits), traits)
    }
    const image = asset.image(UITraitCollection.current)
    SkillTile.cache.set(key, image)
    return image
  }

  private static render(index: number, size: number, traits: UITraitCollection): UIImage {
    const { color, darkGlyph } = SkillTile.colors[index] ?? SkillTile.colors[0]!
    const format = new UIGraphicsImageRendererFormat(traits)
    const bounds = CGRectMake(0, 0, size, size)
    return new UIGraphicsImageRenderer({ bounds, format }).image(() => {
      color.setFill()
      new UIBezierPath({ roundedRect: bounds, cornerRadius: 6 }).fill()
      const configuration = UIImageSymbolConfiguration.withPointSize(size * 0.5, 'semibold')
      const glyph = darkGlyph ? UIColor.black : UIColor.white
      const symbol = UIImage.systemImage('bolt.fill', configuration).withTintColor(glyph, 'alwaysOriginal')
      if (symbol.size.width === 0 || symbol.size.height === 0) return
      const box = size * 0.56
      const scale = Math.min(box / symbol.size.width, box / symbol.size.height)
      const w = symbol.size.width * scale
      const h = symbol.size.height * scale
      symbol.draw(CGRectMake((size - w) / 2, (size - h) / 2, w, h))
    })
  }
}
