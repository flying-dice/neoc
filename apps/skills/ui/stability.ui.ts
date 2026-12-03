/**
 * What the host would show as "Skills ran into a problem", and what a phone would change on its own:
 *
 *  - no window `error` (the host records every one, a benign "ResizeObserver loop" included) and no page error while
 *    the page loads, resizes across both split breakpoints, and opens a skill, Source, the editor, a sheet and an alert;
 *  - iOS text autosizing is off (`text-size-adjust: 100%`), and the text is the size of its UIKit text style.
 */
import { expect, test, type Locator, type Page } from '@playwright/test'

const visible = (l: Locator): Locator => l.locator('visible=true').first()
const button = (page: Page, name: string): Locator => visible(page.getByRole('button', { name, exact: true }))

/** Window `error` events since the page started, as the host's bridge hears them. */
const windowErrors = (page: Page): Promise<string[]> => page.evaluate(() => (globalThis as unknown as { __errors: string[] }).__errors)

test('no window error while the page is loaded, resized and used', async ({ page }) => {
  const pageErrors: string[] = []
  page.on('pageerror', (e) => pageErrors.push(e.message))
  await page.addInitScript(() => {
    const g = globalThis as unknown as { __errors: string[] }
    g.__errors = []
    addEventListener('error', (e) => g.__errors.push(e.message))
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/?state=wide&theme=dark')
  await expect(page.getByRole('heading', { name: /skills?$/ }).first()).toBeVisible()
  for (const width of [1032, 980, 744, 393, 320, 744, 980, 1032, 899, 901, 699, 701, 1440]) {
    await page.setViewportSize({ width, height: 900 })
    await page.waitForTimeout(150)
  }
  await visible(page.getByRole('listitem').filter({ hasText: /^\s*wide-n/ })).click()
  await page.waitForTimeout(300)
  await visible(page.getByRole('tab', { name: 'Source' })).click()
  await visible(page.getByRole('tab', { name: 'Preview' })).click()
  await button(page, 'Edit').click()
  await page.waitForTimeout(300)
  await button(page, 'Cancel').click()
  await page.waitForTimeout(300)
  await button(page, 'Add Skill').click()
  await page.waitForTimeout(300)
  await button(page, 'Cancel').click()
  await page.waitForTimeout(300)
  await button(page, 'More for skill').click()
  await visible(page.getByRole('menu').getByRole('button', { name: 'Delete Skill' })).click()
  await page.waitForTimeout(500)
  expect(await windowErrors(page)).toEqual([])
  expect(pageErrors).toEqual([])
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 393, height: 852 }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

  test('iOS text autosizing is off and the text is its UIKit size', async ({ page }) => {
    await page.goto('/')
    await expect(page.locator('ui-window')).toBeVisible()
    const adjust = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('text-size-adjust') || document.documentElement.style.getPropertyValue('-webkit-text-size-adjust'))
    expect(adjust).toBe('100%')
    await visible(page.getByRole('listitem').filter({ hasText: /^\s*All Skills/ })).click()
    /** The computed font size of a visible text, walking shadow roots. */
    const size = (text: string): Promise<number | null> =>
      page.evaluate((t) => {
        const visit = (root: Document | ShadowRoot): number | null => {
          const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
          for (let n = walker.nextNode(); n; n = walker.nextNode())
            if (n.textContent?.trim() === t && n.parentElement?.checkVisibility()) return parseFloat(getComputedStyle(n.parentElement).fontSize)
          for (const el of root.querySelectorAll('*')) if (el.shadowRoot) { const s = visit(el.shadowRoot); if (s) return s }
          return null
        }
        return visit(document)
      }, text)
    await expect.poll(() => size('code-review')).toBe(17) // a row title: Body
    expect(await size('7 skills')).toBe(13) // a header: Footnote
  })
})
