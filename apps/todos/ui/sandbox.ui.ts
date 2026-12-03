/**
 * The built page inside a frame sandboxed as the host frames it (`allow-scripts allow-forms`, no `allow-same-origin`),
 * under the host's page policy (`ui/sandbox-server.ts`). Its origin is opaque, so storage, cookies and service workers
 * throw there: the page must start, show its todos and work without touching any of them.
 */
import { expect, test, type ConsoleMessage } from '@playwright/test'

const PORT = Number(process.env.TODOS_SANDBOX_PORT ?? 5694)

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
  await expect.poll(() => page.frames().some((f) => f.url().includes('/index.html'))).toBe(true)
  const frame = page.frames().find((f) => f.url().includes('/index.html'))!
  expect(await frame.evaluate(() => { try { void localStorage.length; return 'readable' } catch { return 'refused' } })).toBe('refused')

  // it started: no error on the way (a refused API throws as the bundle loads)
  await app.getByTestId('todos-count').waitFor({ timeout: 5000 }).catch(() => {})
  expect(problems).toEqual([])
  await expect(app.getByTestId('todos-count')).toHaveText('4 Todos')
  // the controls that use Framework7's modules work: a todo's details, the Due sheet's calendar, the New List sheet
  await app.getByTestId('todos-open-1').click()
  await expect(app.getByTestId('todos-detail-title')).toHaveValue('Call the dentist')
  await app.getByTestId('todos-detail-due').locator('a').click()
  await expect(app.locator('.todos-due-sheet .calendar-day').first()).toBeVisible()
  await app.getByTestId('todos-due-cancel').click()
  await app.getByTestId('todos-new-list').click()
  await expect(app.locator('#todos-sheet-name')).toBeVisible()
  expect(problems).toEqual([])
})
