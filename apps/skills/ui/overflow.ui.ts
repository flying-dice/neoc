/**
 * No screen is wider than a phone: with content that stresses width (`?state=wide`: a long name, a long tag, a long
 * file name, a long unbroken word and URL in Markdown and Source, a wide code block, a Markdown table), in a mobile
 * context (layout viewport emulated, so overflow would zoom the page out), the document never scrolls sideways, the page
 * is not scaled, and no column's own content pans sideways.
 */
import { expect, test, type Page } from '@playwright/test'

/** The page and every visible column fit the screen. */
async function fits(page: Page, screen: string): Promise<void> {
  await page.waitForTimeout(450)
  const r = await page.evaluate(() => {
    const columns = [...document.querySelectorAll<HTMLElement>('.page-content')]
      .filter((el) => el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden')
      .filter((el) => el.scrollWidth > el.clientWidth + 1)
      .map((el) => `${el.closest('[data-testid]')?.getAttribute('data-testid') ?? el.className}: ${el.scrollWidth} > ${el.clientWidth}`)
    return { scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth, scale: window.visualViewport?.scale ?? 1, columns }
  })
  expect.soft(r.scrollWidth, `${screen}: the document is ${r.scrollWidth} wide on a ${r.innerWidth} screen`).toBeLessThanOrEqual(r.innerWidth)
  expect.soft(r.scale, `${screen}: the page is scaled`).toBe(1)
  expect.soft(r.columns, `${screen}: a column pans sideways`).toEqual([])
}

const tap = (page: Page, testid: string) => page.getByTestId(testid).locator('a').first().click()

for (const [width, height] of [
  [393, 852],
  [320, 568]
] as const) {
  test.describe(`a ${width} by ${height} phone`, () => {
    test.use({ viewport: { width, height }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

    test('every screen fits the width', async ({ page }) => {
      await page.goto('/?state=wide')
      await expect(page.locator('.framework7-root')).toBeVisible()
      await fits(page, 'library')
      await tap(page, 'skills-library-all')
      await fits(page, 'list')
      await page.getByTestId('skills-skill-wide').locator('a.item-link').click()
      await fits(page, 'detail, Preview')
      await page.getByTestId('skills-tab-source').click()
      await fits(page, 'detail, Source')
      await page.getByTestId('skills-tab-preview').click()

      await page.getByTestId('skills-more').click()
      await fits(page, 'More menu')
      await page.getByTestId('skills-menu-rename').locator('a').click()
      await fits(page, 'Rename Skill sheet')
      await page.getByTestId('skills-sheet-cancel').click()
      await page.getByTestId('skills-more').click()
      await page.getByTestId('skills-menu-delete').locator('a').click()
      await fits(page, 'Delete Skill alert')
      await page.getByTestId('skills-confirm-cancel').click()
      await tap(page, 'skills-add-file')
      await fits(page, 'New File sheet')
      await page.getByTestId('skills-sheet-cancel').click()

      await page.getByTestId('skills-edit').click()
      await fits(page, 'editor, Write')
      await page.getByTestId('skills-editor-preview').click()
      await fits(page, 'editor, Preview')
      await page.getByTestId('skills-editor-cancel').click()

      await page.locator('[data-testid^="skills-file-docs/"] a').click()
      await fits(page, 'Markdown file, Preview')
      await page.getByTestId('skills-tab-source').click()
      await fits(page, 'Markdown file, Source')
      await page.getByTestId('skills-more').click()
      await page.getByTestId('skills-menu-rename').locator('a').click()
      await fits(page, 'Rename File sheet')
      await page.getByTestId('skills-sheet-cancel').click()
      await page.getByTestId('skills-detail-back').click()
      await page.getByTestId('skills-file-scripts/wide.sh').locator('a').click()
      await fits(page, 'shell file')

      await page.getByTestId('skills-detail-back').click()
      await page.getByTestId('skills-detail-back').click()
      await page.getByTestId('skills-add').click()
      await fits(page, 'New Skill sheet')
    })
  })
}
