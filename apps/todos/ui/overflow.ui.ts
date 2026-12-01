/**
 * No screen is wider than a phone: with content that stresses width (`?state=wide`: long todo titles with an unbroken
 * word, long notes with a long URL, list names of 60 characters), in a mobile context (layout viewport emulated, so
 * overflow would zoom the page out), the document never scrolls sideways, the page is not scaled, and no column's own
 * content pans sideways, on every screen, sheet and alert.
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

const LONG_NAME = 'L'.repeat(60)

for (const [width, height] of [
  [393, 852],
  [320, 568]
] as const) {
  test.describe(`a ${width} by ${height} phone`, () => {
    test.use({ viewport: { width, height }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

    test('every screen fits the width', async ({ page }) => {
      await page.goto('/?state=wide')
      await expect(page.getByTestId('todos-smart-all')).toBeVisible()
      await fits(page, 'Lists')

      await page.getByTestId('todos-smart-all').click()
      await expect(page.getByTestId('todos-count')).toHaveText('3 Todos')
      await fits(page, 'All, with long titles and notes')
      await page.getByTestId('todos-open-1').click()
      await expect(page.getByTestId('todos-detail-title')).toBeVisible()
      await fits(page, 'details of a long todo')
      await page.getByTestId('todos-detail-due').locator('a').click()
      await expect(page.locator('.todos-due-sheet .calendar-day').first()).toBeVisible()
      await fits(page, 'Due sheet')
      await page.getByTestId('todos-due-cancel').click()
      await page.getByTestId('todos-detail-back').click()
      await page.getByTestId('todos-open-2').click()
      await fits(page, 'details of an unbroken title and a long URL')
      await page.getByTestId('todos-detail-delete').click()
      await expect(page.getByTestId('todos-toast')).toBeVisible()
      await fits(page, 'Undo offer for a long title')
      await page.getByTestId('todos-undo').click()

      await page.getByTestId('todos-list-back').click()
      await page.getByTestId('todos-smart-completed').click()
      await fits(page, 'Completed, a long title')
      await page.getByTestId('todos-list-back').click()
      await page.getByTestId('todos-list-2').locator('a').click()
      await fits(page, 'a list with a 60-character name')
      await page.getByTestId('todos-more').click()
      await fits(page, 'More menu')
      await page.getByTestId('todos-menu-delete-list').locator('a').click()
      await expect(page.getByTestId('todos-confirm')).toBeVisible()
      await fits(page, 'Delete List alert naming a long list')
      await page.getByTestId('todos-confirm-cancel').click()

      await page.getByTestId('todos-list-back').click()
      await page.getByTestId('todos-new-list').click()
      await page.locator('#todos-sheet-name').fill(`${LONG_NAME} and more`)
      await expect(page.getByTestId('todos-sheet-footer')).toHaveText('Use 60 characters or fewer.')
      await fits(page, 'New List sheet, a name too long')
      await page.locator('#todos-sheet-name').fill(LONG_NAME.toLowerCase())
      await expect(page.getByTestId('todos-sheet-footer')).toContainText('already')
      await fits(page, 'New List sheet, a long name taken')
      await page.getByTestId('todos-sheet-cancel').click()
    })

    test('the failed-change banner fits the width, over the todos and over the details', async ({ page }) => {
      await page.goto('/?state=wide&fail')
      await page.getByTestId('todos-smart-all').click()
      await page.getByTestId('todos-check-2').click({ force: true })
      await expect(page.locator('.todos-col-list [data-testid="todos-banner"]')).toBeVisible()
      await fits(page, 'banner over the todos')
      await page.getByTestId('todos-open-1').click()
      await expect(page.getByTestId('todos-detail-title')).toBeVisible()
      await expect(page.locator('.todos-col-detail [data-testid="todos-banner"]')).toBeVisible()
      await fits(page, 'banner over the details')
    })
  })
}
