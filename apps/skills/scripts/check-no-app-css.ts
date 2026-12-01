#!/usr/bin/env bun
/**
 * The Skills page writes no CSS of its own (uikit-lit's rule, `examples/projects/web/check-no-app-css.mjs` in the kit):
 * every look comes from kit APIs used the way a Swift app uses UIKit. The only exceptions are explicit calls that mirror
 * an explicit Swift call, each listed in UIKIT_MAPPING.md's "CSS allowlist" table as `path:line` with the Swift call it
 * mirrors. It also checks the built page (`dist/static`, when built) for `!important` written by the app and for the vos
 * kit's tokens and files, which must not reach this frame.
 *
 *   bun run check:css
 *
 * Fails on any match outside the allowlist, on allowlist entries that no longer match, and on vos kit tokens in the build.
 */
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { join, relative } from 'node:path'

const here = join(import.meta.dir, '..')
const roots = ['src']

/** What counts as app-level CSS. */
const patterns: [string, RegExp][] = [
  ['<style', /<style\b/],
  ['css`', /\bcss\s*`/],
  ['unsafeCSS', /\bunsafeCSS\b/],
  // An HTML style attribute, not a variable named style (`const style = new NSMutableParagraphStyle()`).
  ['style=', /(?<!\b(?:const|let|var)\s+)\bstyle\s*=(?!=)/],
  ['.style', /\.style\s*(\.|\[|=(?!=))/],
  ['setAttribute(style)', /setAttribute\(\s*['"`]style['"`]/],
  ['styleMap', /\bstyleMap\b/],
  ['cssText', /\bcssText\b/],
  ['adoptedStyleSheets', /\badoptedStyleSheets\b/],
  ['CSSStyleSheet', /\bCSSStyleSheet\b/],
  ["setProperty('--", /setProperty\(\s*['"`]--/],
  ['!important', /!important/],
  ['.css import', /import\s+['"][^'"]+\.css['"]/]
]

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) return files(path)
    return /\.(ts|js|mjs|html)$/.test(name) && !/\.test\.ts$/.test(name) ? [path] : []
  })
}

/** `path:line` entries from UIKIT_MAPPING.md's "CSS allowlist" section. */
function allowlist(): Set<string> {
  const mapping = readFileSync(join(here, 'UIKIT_MAPPING.md'), 'utf8')
  const section = mapping.split(/^## /m).find((s) => s.startsWith('CSS allowlist'))
  if (!section) throw new Error('UIKIT_MAPPING.md has no "## CSS allowlist" section')
  return new Set([...section.matchAll(/^\|\s*`([^`]+:\d+)`/gm)].map((m) => m[1]!))
}

const allowed = allowlist()
const hits: { at: string; name: string; text: string }[] = []
for (const root of roots) {
  for (const file of files(join(here, root))) {
    const rel = relative(here, file)
    readFileSync(file, 'utf8')
      .split('\n')
      .forEach((text, i) => {
        // comments may name these words
        if (/^\s*(\*|\/\/|\/\*)/.test(text)) return
        for (const [name, re] of patterns) if (re.test(text)) hits.push({ at: `${rel}:${i + 1}`, name, text: text.trim() })
      })
  }
}

const violations = hits.filter((h) => !allowed.has(h.at))
const matched = new Set(hits.map((h) => h.at))
const stale = [...allowed].filter((at) => !matched.has(at))
for (const v of violations) console.error(`${v.at}: app CSS (${v.name}) not in the UIKIT_MAPPING.md allowlist: ${v.text}`)
for (const at of stale) console.error(`${at}: allowlisted in UIKIT_MAPPING.md but no CSS there any more; update the allowlist`)

// The built page: none of the vos kit's tokens or files (its stylesheet is `/kit/tokens.css`, its tokens `--ios-*`,
// `--bg-*`, `--text-*`, `--type-*`).
const built = join(here, 'dist/static')
const leaks: string[] = []
if (existsSync(built)) {
  for (const file of files(built).concat(readdirSync(join(built, 'assets')).filter((n) => n.endsWith('.css')).map((n) => join(built, 'assets', n)))) {
    const text = readFileSync(file, 'utf8')
    for (const re of [/\/kit\/(tokens\.css|kit\.js)/, /--(ios|bg|text|type)-[a-z]/, /\bframework7\b/i]) {
      const m = re.exec(text)
      if (m) leaks.push(`${relative(here, file)}: ${m[0]}`)
    }
  }
  for (const l of leaks) console.error(`built page carries something of the vos kit or Framework7: ${l}`)
}

if (violations.length || stale.length || leaks.length) process.exit(1)
console.log(
  `No app CSS outside the allowlist (${allowed.size} allowlisted ${allowed.size === 1 ? 'entry' : 'entries'})${existsSync(built) ? '; the built page carries no vos kit tokens' : ''}.`
)
