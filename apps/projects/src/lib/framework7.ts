/**
 * Framework7, set up once for every screen of Projects: its Svelte components, its iOS theme's sheet and its icon font.
 * The window's light or dark comes from the vos frame (`data-theme` on the page, or the system's when it has none) and
 * is handed to Framework7 as the `dark` class it reads.
 */
import Framework7 from 'framework7/lite-bundle'
import Framework7Svelte from 'framework7-svelte'
import 'framework7/css/bundle'
import 'framework7-icons/css/framework7-icons.css'

type Color = VosApp.Projects.Color

// A vos app runs in a sandboxed frame, where reading `navigator.serviceWorker` throws. Framework7 reads it as it starts
// (to offer service workers, which an app here never registers): it is read as there being none.
try {
  void navigator.serviceWorker
} catch {
  Object.defineProperty(navigator, 'serviceWorker', { value: undefined, configurable: true })
}

Framework7.use(Framework7Svelte)

/** The app's tint (package.json `vos.tint`: indigo), as iOS draws it in light. */
export const TINT = '#5856d6'

/** A palette role of vos, as the Framework7 colour that draws it. */
const COLORS: Readonly<Record<Color, string>> = {
  blue: 'blue',
  indigo: 'deeppurple',
  purple: 'purple',
  pink: 'pink',
  red: 'red',
  orange: 'orange',
  green: 'green',
  teal: 'teal'
}
export const colorOf = (color: string): string => COLORS[color as Color] ?? 'gray'

/** A glyph of the kit's icon set (SF Symbols' names), as Framework7 Icons names it. */
export const iconOf = (name: string): string => name.replaceAll('.', '_')

/** Sheets and popovers slide in and out, or appear at once when the person has asked for less motion. */
export const animate = (): boolean => !window.matchMedia('(prefers-reduced-motion: reduce)').matches

/** Keep the page's `dark` class in step with the frame's theme; returns the way to stop. */
export function followTheme(): () => void {
  const root = document.documentElement
  const system = window.matchMedia('(prefers-color-scheme: dark)')
  const apply = (): void => {
    const theme = root.dataset.theme
    root.classList.toggle('dark', theme === 'dark' || (theme !== 'light' && system.matches))
  }
  apply()
  const watch = new MutationObserver(apply)
  watch.observe(root, { attributes: true, attributeFilter: ['data-theme'] })
  system.addEventListener('change', apply)
  return () => {
    watch.disconnect()
    system.removeEventListener('change', apply)
  }
}

/** Put the focus on what a test id names: the control itself, or the first one inside it. */
export function focusOn(scope: ParentNode | undefined, testid: string): void {
  const host = scope?.querySelector<HTMLElement>(`[data-testid="${testid}"]`)
  const control = host?.matches('a, button, input, textarea, select') ? host : host?.querySelector<HTMLElement>('a, button, input, textarea, select')
  ;(control ?? host)?.focus()
}
