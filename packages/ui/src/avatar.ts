/**
 * A member's avatar, as the shell (`Avatar`) and the app kit (`ui-avatar`, through the `kit:avatar` alias) draw it: the
 * member's picture, or else an icon or their initials on a colour. The wire value (`MemberRow.avatar`) is an icon name, a
 * colour (a palette token or a `#rrggbb`), or a picture: a PNG, JPEG or WebP `data:` URL the page made from a file the
 * person chose (`pictureOf`). Without one, the initials of the name are drawn on a palette colour picked by the name, so
 * the same person always has the same one.
 *
 * Text and glyphs on a colour take the kit's ink for it (`inkFor`), which holds 4.5:1 on every palette token in both
 * colour schemes and on any hex.
 */
import { cssColor, inkFor } from './contrast'
import { icons, type IconName } from './icons'

/** How many pixels across a picture is kept. */
export const PICTURE_SIZE = 256

/** The kinds of file a picture may be chosen from. A GIF is kept as its first frame. */
export const PICTURE_TYPES = 'image/png,image/jpeg,image/webp,image/gif'

/** The pictures the host keeps: a PNG, JPEG or WebP `data:` URL. */
const PICTURE = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+=*$/

/** The palette colours initials are drawn on: the palette without its grays. */
export const TINTS = [
  'blue',
  'red',
  'green',
  'orange',
  'yellow',
  'purple',
  'pink',
  'indigo',
  'teal',
  'mint',
  'cyan',
  'brown'
] as const

/** The palette colour of a name: always the same one for it. */
export function tintOf(name: string): (typeof TINTS)[number] {
  // FNV-1a over the name's UTF-16 code units
  let hash = 0x811c9dc5
  for (let i = 0; i < name.length; i++) hash = Math.imul(hash ^ name.charCodeAt(i), 0x01000193)
  return TINTS[(hash >>> 0) % TINTS.length]!
}

/** The first letter of the name's first two words, in capitals: `Ada Lovelace` is `AL`, `writer` is `W`. */
export function initialsOf(name: string): string {
  const words = name.trim().split(/\s+/).filter(Boolean)
  return words
    .slice(0, 2)
    .map((word) => Array.from(word)[0]!)
    .join('')
    .toLocaleUpperCase()
}

/** What an avatar shows: a picture, or an icon or initials in `ink` on `fill` (CSS colours). */
export type AvatarLook =
  | { kind: 'picture'; src: string }
  | { kind: 'icon'; icon: IconName; fill: string; ink: string }
  | { kind: 'initials'; initials: string; fill: string; ink: string }

/** What the avatar of `name`, whose wire avatar is `avatar` (absent or empty for none), shows. */
export function avatarLook(name: string, avatar?: string | null): AvatarLook {
  const value = avatar ?? ''
  if (PICTURE.test(value)) return { kind: 'picture', src: value }
  const own = cssColor(value)
  const colour = own === undefined ? tintOf(name) : value
  const fill = cssColor(colour)!
  const ink = inkFor(colour)!
  if (Object.hasOwn(icons, value)) return { kind: 'icon', icon: value as IconName, fill, ink }
  return { kind: 'initials', initials: initialsOf(name), fill, ink }
}

/** The square in the middle of a `width` by `height` picture, the part that is kept: its corner and its side. */
export function squareOf(width: number, height: number): { x: number; y: number; side: number } {
  const side = Math.min(width, height)
  return { x: Math.floor((width - side) / 2), y: Math.floor((height - side) / 2), side }
}

/**
 * The picture kept for a chosen file: the square in its middle, drawn 256 pixels across, as a WebP `data:` URL (a JPEG
 * one in a browser that cannot make WebP: a PNG of a photo this size can be more than the host keeps). Rejects a file
 * that is not a picture the browser can read.
 */
export async function pictureOf(file: Blob): Promise<string> {
  const bitmap = await createImageBitmap(file)
  try {
    const { x, y, side } = squareOf(bitmap.width, bitmap.height)
    const canvas = document.createElement('canvas')
    canvas.width = PICTURE_SIZE
    canvas.height = PICTURE_SIZE
    const context = canvas.getContext('2d')
    if (!context) throw new Error('This browser cannot draw the picture.')
    context.imageSmoothingQuality = 'high'
    context.drawImage(bitmap, x, y, side, side, 0, 0, PICTURE_SIZE, PICTURE_SIZE)
    // a browser that cannot make the type asked for makes a PNG instead
    const webp = canvas.toDataURL('image/webp', 0.9)
    if (webp.startsWith('data:image/webp;')) return webp
    // a JPEG has no transparency: what was transparent is white, not black
    context.globalCompositeOperation = 'destination-over'
    context.fillStyle = '#ffffff'
    context.fillRect(0, 0, PICTURE_SIZE, PICTURE_SIZE)
    return canvas.toDataURL('image/jpeg', 0.9)
  } finally {
    bitmap.close()
  }
}
