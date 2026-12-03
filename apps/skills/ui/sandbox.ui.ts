/**
 * The built page inside a frame sandboxed as the host frames it (`allow-scripts allow-forms`, no `allow-same-origin`),
 * under the host's page policy (`ui/sandbox-server.ts`). Its origin is opaque, so storage, cookies and service workers
 * throw there: the page must start, show its skills and work without touching any of them, and its fonts and symbols
 * (bundled files of the page, no CDN) must load under `font-src 'self'`.
 */
import { expect, test, type ConsoleMessage } from '@playwright/test'

const PORT = Number(process.env.SKILLS_SANDBOX_PORT ?? 5672)

test('the built page starts and works in the host’s sandboxed frame', async ({ page }) => {
  const problems: string[] = []
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
  page.on('console', (m: ConsoleMessage) => {
    if (m.type() === 'error') problems.push(`console.error: ${m.text()}`)
  })
  page.on('requestfailed', (r) => problems.push(`request failed: ${r.url()} ${r.failure()?.errorText ?? ''}`))
  page.on('response', (r) => {
    if (r.status() >= 400) problems.push(`HTTP ${r.status()}: ${r.url()}`)
  })
  await page.setViewportSize({ width: 980, height: 640 })
  await page.goto(`http://localhost:${PORT}/host.html`)
  const app = page.frameLocator('#app')

  // the frame really is opaque: the page cannot read its own storage
  const frame = page.frames().find((f) => f.url().includes('/index.html'))!
  expect(await frame.evaluate(() => { try { void localStorage.length; return 'readable' } catch { return 'refused' } })).toBe('refused')

  // it started: no error on the way (a refused API or a blocked font throws or logs as the bundle loads)
  await expect(app.getByRole('heading', { name: '7 skills' })).toBeVisible({ timeout: 10_000 })
  // the kit's bundled text face loaded from the page's own origin (font-src 'self')
  expect(await frame.evaluate(async () => (await document.fonts.load('17px "UIKit Text"')).map((f) => f.status))).toEqual(['loaded'])
  await app.getByRole('listitem', { name: /^code-review,/ }).click()
  await expect(app.getByRole('navigation').filter({ hasText: 'code-review' })).toBeVisible()
  await app.getByRole('tab', { name: 'Source' }).click()
  await expect(app.getByText('name: code-review')).toBeVisible()
  expect(problems).toEqual([])
})
