/**
 * The colours of the icon tiles and the colour swatches: the iOS palette, in light and dark, and for each the glyph
 * colour (white or black, whichever has the higher contrast on it, as the design picks it so a glyph keeps 3:1).
 */
type Color = VosApp.Todos.Color
export type TileColor = Color | 'gray'

/** The palette, light then dark. */
export const PALETTE: Readonly<Record<TileColor, readonly [string, string]>> = {
  blue: ['#007aff', '#0a84ff'],
  red: ['#ff3b30', '#ff453a'],
  orange: ['#ff9500', '#ff9f0a'],
  yellow: ['#ffcc00', '#ffd60a'],
  green: ['#34c759', '#30d158'],
  purple: ['#af52de', '#bf5af2'],
  brown: ['#a2845e', '#ac8e68'],
  gray: ['#8e8e93', '#8e8e93']
}

/** A colour's name as it is spoken. */
export const COLOR_NAMES: Readonly<Record<Color, string>> = {
  blue: 'Blue',
  red: 'Red',
  orange: 'Orange',
  yellow: 'Yellow',
  green: 'Green',
  purple: 'Purple',
  brown: 'Brown'
}

/** WCAG relative luminance of `#rrggbb`. */
export function luminance(hex: string): number {
  const channel = (i: number): number => {
    const c = parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(0) + 0.7152 * channel(1) + 0.0722 * channel(2)
}

/** White or black, whichever holds the higher contrast on `hex`. */
export function glyphOn(hex: string): '#fff' | '#000' {
  const l = luminance(hex)
  return 1.05 / (l + 0.05) >= (l + 0.05) / 0.05 ? '#fff' : '#000'
}
