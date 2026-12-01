/**
 * The built page inside a frame sandboxed as the host frames it (`allow-scripts allow-forms`, no `allow-same-origin`),
 * under the host's page policy (`ui/sandbox-server.ts`). Its origin is opaque, so storage, cookies and service workers
 * throw there: the page must start, show its services and work without touching any of them.
 */
import { expect, test, type ConsoleMessage } from '@playwright/test'

const PORT = Number(process.env.SERVICES_SANDBOX_PORT ?? 5674)

test('the built page starts and works in the host’s sandboxed frame', async ({ page }) => {
  const problems: string[] = []
  page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`))
  page.on('console', (m: ConsoleMessage) => {
    if (m.type() === 'error') problems.push(`console.error: ${m.text()}`)
  })
  await page.setViewportSize({ width: 980, height: 640 })
  await page.goto(`http://localhost:${PORT}/host.html`)
  const app = page.frameLocator('#app')

  // the frame really is opaque: the page cannot read its own storage
  const frame = page.frames().find((f) => f.url().includes('/index.html'))!
  expect(await frame.evaluate(() => { try { void localStorage.length; return 'readable' } catch { return 'refused' } })).toBe('refused')

  // it started: no error on the way (a refused API throws as the bundle loads)
  await app.getByTestId('services-summary').waitFor({ timeout: 5000 }).catch(() => {})
  expect(problems).toEqual([])
  await expect(app.getByTestId('services-summary')).toHaveText('4 running of 10')
  await app.getByTestId('services-item-nginx').locator('a.item-link').click()
  await expect(app.locator('.services-col-detail .navbar .title')).toHaveText('nginx')
  await app.getByTestId('services-detail-stop').click()
  await expect(app.getByTestId('services-detail-state')).toContainText('Stopped')
  await app.getByTestId('services-register').click()
  await expect(app.locator('#services-form-label')).toBeVisible()
  expect(problems).toEqual([])
})
