/**
 * The frame's token sheet (`/kit/tokens.css`): the shell's own `tokens.css` and `base.css`, joined. The kit does not keep
 * a second copy of the values, so an app frame and the shell cannot drift apart; `packages/kit/src/tokens.test.ts` holds
 * every `var(--x)` a component reads to this output.
 */
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const STYLES = resolve(import.meta.dirname, '../packages/ui/src/styles')

/** The bundled font file, which the kit's build writes next to the sheet, at `/kit/fonts/` (fonts.css). */
export const FONT_FILE = resolve(STYLES, '../fonts/InterVariable.woff2')


/**
 * The sheet. `fonts` is where the font file is, relative to the sheet (`fonts/` for `/kit/tokens.css`); without it
 * the sheet has no `@font-face`, and whoever loads it loads `fonts.css` itself (the kit's Storybook, through Vite).
 */
export function buildTokensCss(fonts?: string): string {
  const part = (file: string): string => readFileSync(join(STYLES, file), 'utf8').trimEnd()
  return [
    '/* vos app kit: design tokens and the base reset. Generated from packages/ui/src/styles; do not edit. */',
    ...(fonts === undefined ? [] : [part('fonts.css').replaceAll("url('../fonts/", `url('${fonts}`)]),
    part('tokens.css'),
    part('base.css'),
    part('frame.css'),
    ''
  ].join('\n\n')
}
