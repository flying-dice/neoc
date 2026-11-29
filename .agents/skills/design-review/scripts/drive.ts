#!/usr/bin/env bun
/**
 * Drive a built Storybook through a journey of your own (references/interact.md): the keyboard, Escape, Cancel with
 * something typed, where the focus goes. The capture only renders and pokes each story; a journey is a person using it.
 *
 *   bun .agents/skills/design-review/scripts/drive.ts <book> <journey.ts> [--dark] [--width <px>] [--height <px>] [--frame <w>x<h>] [--scale <n>]
 *
 * <book> is found as `capture.ts` finds it, and its storybook-static must be built (`capture.ts <book> --build` does).
 *
 * --width/--height size the page (the viewport). A story tagged `app` draws its view in an AppWindow, a fixed box that
 * the viewport does not narrow: size that box with --frame <w>x<h> (`--frame 375x700` is Slide Over, `590x780` half of
 * Split View, `1180x780` full), as capture.ts does through the story's `width` and `height` args. Without --width and
 * --height, --frame gives the page capture.ts's 1280 × 900, so the frame and its wallpaper fit. The AppWindow clamps
 * to the app's minimum size, as a real window does.
 * The journey is a module whose default export is called with:
 *   page             a Playwright page, 1180 × 820 (iPad landscape) unless --width/--height/--frame say otherwise, at
 *                    --scale device pixels a point (default 1; 2 to see hairlines as a Retina screen draws them)
 *   open(id)         load a story by its id (index.json lists them) and wait for its fonts and first render
 *   focused()        where the focus is, through shadow roots: `<data-testid or tag of the host>><tag inside>`
 *   resize(w, h)     an app story's AppWindow to that size while it is open, as a person drags its edge: the state
 *                    stays (the selection, the typed text), so narrowing and back can be driven
 *   shot(name)       a picture at test-results/design-review/<book>/drive/<name>.png, to look at
 * and prints what it finds. Write it in your scratchpad, not in the repository:
 *
 *   export default async ({ page, open, focused, resize, shot }) => {
 *     await open('pages-skills--skills')
 *     await page.keyboard.press('Tab'); console.log('first stop', await focused())
 *     await page.keyboard.press('Enter'); console.log('after Return', await focused())
 *     await page.keyboard.press('Escape'); await shot('after-escape')
 *     await resize(375, 700); await shot('slide-over') // a story tagged `app`; see --frame to start at a size
 *   }
 */
import { existsSync, mkdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { chromium, type Page } from '@playwright/test'

const ROOT = resolve(import.meta.dir, '../../../..')
const args = process.argv.slice(2)
const option = (name: string): string | undefined => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined)
const [book, journey] = args.filter((a, i) => !a.startsWith('--') && !['--width', '--height', '--frame', '--scale'].includes(args[i - 1] ?? ''))
if (!book || !journey) {
  console.error('usage: drive.ts <book> <journey.ts> [--dark] [--width <px>] [--height <px>] [--frame <w>x<h>] [--scale <n>]')
  process.exit(2)
}
const dir = [join(ROOT, 'apps', book), join(ROOT, 'packages', book), join(ROOT, book)].find((d) => existsSync(join(d, 'storybook-static', 'index.json')))
if (!dir) {
  console.error(`${book}: no built Storybook; run capture.ts ${book} --build first`)
  process.exit(2)
}
const staticDir = join(dir, 'storybook-static')
const out = join(ROOT, 'test-results', 'design-review', book, 'drive')
mkdirSync(out, { recursive: true })

const server = Bun.serve({
  port: 0,
  fetch(req) {
    const path = decodeURIComponent(new URL(req.url).pathname)
    const file = Bun.file(join(staticDir, path === '/' ? 'index.html' : path))
    return file.size ? new Response(file) : new Response('not found', { status: 404 })
  }
})
const theme = args.includes('--dark') ? 'Dark' : 'Light'
// an app story's AppWindow takes its size from the story's args, as capture.ts sets them
const frameArg = option('--frame')
const frame = frameArg?.match(/^(\d+)x(\d+)$/)
if (frameArg && !frame) {
  console.error(`--frame ${frameArg}: expected <w>x<h>, like 375x700`)
  process.exit(2)
}
const frameArgs = frame ? `&args=width:${frame[1]};height:${frame[2]}` : ''
const browser = await chromium.launch()
const page: Page = await browser.newPage({
  viewport: { width: Number(option('--width') ?? (frame ? 1280 : 1180)), height: Number(option('--height') ?? (frame ? 900 : 820)) },
  deviceScaleFactor: Number(option('--scale') ?? 1),
  // the locale and time zone of the e2e suite (playwright.config.ts), as capture.ts uses
  locale: 'en-GB',
  timezoneId: 'Europe/London'
})
page.on('pageerror', (e) => console.log(`page error: ${e.message}`))

const open = async (id: string): Promise<void> => {
  await page.goto(`http://localhost:${server.port}/iframe.html?id=${id}&viewMode=story&globals=theme:${theme}${frameArgs}`)
  await page.waitForSelector('#storybook-root > *, #root > *', { state: 'attached' })
  await page.evaluate(() => document.fonts.load('17px InterVariable').then(() => document.fonts.ready, () => document.fonts.ready))
  await page.waitForTimeout(300)
}
const focused = (): Promise<string> =>
  page.evaluate(() => {
    let a: Element | null = document.activeElement
    const host = a?.getAttribute('data-testid') ?? a?.localName
    while (a?.shadowRoot?.activeElement) a = a.shadowRoot.activeElement
    return `${host}>${a?.localName}`
  })
const resize = async (width: number, height?: number): Promise<void> => {
  await page.evaluate(([w, h]) => {
    const win = document.querySelector<HTMLElement>('[data-testid=app-window]')
    if (!win) throw new Error('resize: no AppWindow in this story (tagged `app` stories have one)')
    win.style.width = `${w}px`
    if (h) win.style.height = `${h}px`
  }, [width, height ?? 0] as const)
  await page.waitForTimeout(300)
}
const shot = async (name: string): Promise<void> => {
  await page.screenshot({ path: join(out, `${name}.png`) })
}

try {
  const run = (await import(pathToFileURL(resolve(journey)).href)).default as (t: object) => Promise<void>
  await run({ page, open, focused, resize, shot })
} finally {
  await browser.close()
  server.stop()
}
