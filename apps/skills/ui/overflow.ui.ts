/**
 * No screen is wider than a phone: with content that stresses width (`?state=wide`: a long name, a long tag, a long
 * file name, a long unbroken word and URL in Markdown and Source, a wide code block, a Markdown table), in a mobile
 * context (layout viewport emulated, so overflow would zoom the page out), the document never scrolls sideways, the page
 * is not scaled, and no list pans sideways. Only a code block or table box (`skills-scroll-box`) may scroll inside
 * itself (decision 009): its scroll view (`skills-scroll-box`) may pan inside the box.
 */
import { expect, test, type Locator, type Page } from '@playwright/test'

/** The page, and every visible list and scroll view other than a code or table box, fit the screen. */
async function fits(page: Page, screen: string): Promise<void> {
  await page.waitForTimeout(500)
  const r = await page.evaluate(() => {
    const all = (root: Document | ShadowRoot): Element[] =>
      [...root.querySelectorAll('*')].flatMap((el) => [el, ...(el.shadowRoot ? all(el.shadowRoot) : [])])
    const panning = all(document)
      .filter((el): el is HTMLElement => el instanceof HTMLElement && /^(ui-collection-view|ui-scroll-view|ui-text-view)$/.test(el.localName))
      .filter((el) => el.checkVisibility() && el.scrollWidth > el.clientWidth + 1)
      .filter((el) => !(el.parentElement?.localName === 'skills-scroll-box'))
      .map((el) => `${el.localName}${el.getAttribute('aria-label') ? ` "${el.getAttribute('aria-label')}"` : ''}: ${el.scrollWidth} > ${el.clientWidth}`)
    const boxes = all(document).filter((el) => el.localName === 'skills-scroll-box' && (el as HTMLElement).checkVisibility())
    const wideBoxes = boxes.filter((el) => (el as HTMLElement).getBoundingClientRect().right > window.innerWidth + 1).length
    return { scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth, scale: window.visualViewport?.scale ?? 1, panning, wideBoxes }
  })
  expect.soft(r.scrollWidth, `${screen}: the document is ${r.scrollWidth} wide on a ${r.innerWidth} screen`).toBeLessThanOrEqual(r.innerWidth)
  expect.soft(r.scale, `${screen}: the page is scaled`).toBe(1)
  expect.soft(r.panning, `${screen}: a view pans sideways`).toEqual([])
  expect.soft(r.wideBoxes, `${screen}: a code or table box runs past the screen`).toBe(0)
}

const visible = (l: Locator): Locator => l.locator('visible=true').first()
const button = (page: Page, name: string): Locator => visible(page.getByRole('button', { name, exact: true }))
const listitem = (page: Page, text: RegExp): Locator => visible(page.getByRole('listitem').filter({ hasText: text }))
/** The back button, named for the screen it returns to. */
const back = (page: Page, to: RegExp): Promise<void> => visible(page.getByRole('button', { name: to })).click()

for (const [width, height] of [
  [393, 852],
  [320, 568]
] as const) {
  test.describe(`a ${width} by ${height} phone`, () => {
    test.use({ viewport: { width, height }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

    test('every screen fits the width', async ({ page }) => {
      test.setTimeout(240_000)
      await page.goto('/?state=wide')
      await expect(page.locator('ui-window')).toBeVisible()
      await fits(page, 'library')
      await listitem(page, /^\s*All Skills/).click()
      await fits(page, 'list')
      await listitem(page, /^\s*wide-n/).click()
      await fits(page, 'detail, Preview')
      const skillTabs = page.getByRole('tablist', { name: 'Preview or source' })
      await visible(skillTabs.getByRole('tab', { name: 'Source' })).click()
      await fits(page, 'detail, Source')
      await visible(skillTabs.getByRole('tab', { name: 'Preview' })).click()

      await button(page, 'More for skill').click()
      await fits(page, 'More menu')
      await visible(page.getByRole('menu').getByRole('button', { name: 'Rename Skill…' })).click()
      await fits(page, 'Rename Skill sheet')
      await button(page, 'Cancel').click()
      await page.waitForTimeout(500)
      await button(page, 'More for skill').click()
      await visible(page.getByRole('menu').getByRole('button', { name: 'Delete Skill' })).click()
      await fits(page, 'Delete Skill alert')
      await button(page, 'Cancel').click()
      await page.waitForTimeout(500)
      await listitem(page, /^\s*Add File…/).click()
      await fits(page, 'New File sheet')
      await button(page, 'Cancel').click()
      await page.waitForTimeout(500)

      await button(page, 'Edit').click()
      await fits(page, 'editor, Write')
      await visible(page.getByRole('tablist', { name: /^Write or preview/ }).getByRole('tab', { name: 'Preview' })).click()
      await fits(page, 'editor, Preview')
      await button(page, 'Cancel').click()
      await page.waitForTimeout(500)

      await listitem(page, /^\s*docs\//).click()
      await fits(page, 'Markdown file, Preview')
      // The pushed file screen's tabs: the skill's, under it in the stack, come first.
      await page.getByRole('tablist', { name: 'Preview or source' }).getByRole('tab', { name: 'Source' }).locator('visible=true').last().click()
      await fits(page, 'Markdown file, Source')
      await button(page, 'More for file').click()
      await visible(page.getByRole('menu').getByRole('button', { name: 'Rename File…' })).click()
      await fits(page, 'Rename File sheet')
      await button(page, 'Cancel').click()
      await page.waitForTimeout(500)
      await back(page, /^wide-n+$/)
      await listitem(page, /^\s*scripts\/wide\.sh/).click()
      await fits(page, 'shell file')

      await back(page, /^wide-n+$/)
      await back(page, /^All Skills$/)
      await button(page, 'Add Skill').click()
      await fits(page, 'New Skill sheet')
    })
  })
}
