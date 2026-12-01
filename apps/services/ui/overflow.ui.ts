/**
 * No screen is wider than a phone: with content that stresses width (`?state=wide`: a 185-character name, long program
 * paths and arguments, a long unbroken description, a long variable), in a mobile context (layout viewport emulated, so
 * overflow would zoom the page out), the document never scrolls sideways, the page is not scaled, and no column's own
 * content pans sideways: on every screen, sheet, menu and alert.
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

const WIDE = `wide-${'n'.repeat(180)}`
const LONG = 'supercalifragilisticexpialidocious'.repeat(5)
const PATH = `/opt/${'very-long-folder-name/'.repeat(8)}binary`

for (const [width, height] of [
  [393, 852],
  [320, 568]
] as const) {
  test.describe(`a ${width} by ${height} phone`, () => {
    test.use({ viewport: { width, height }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

    test('every screen fits the width', async ({ page }) => {
      await page.goto('/?state=wide&deny')
      await expect(page.locator('.framework7-root')).toBeVisible()
      await fits(page, 'filters')
      await page.getByTestId('services-filter-all').locator('a').click()
      await fits(page, 'list')
      await page.getByTestId(`services-item-${WIDE}`).locator('a.item-link').click()
      await fits(page, 'service')
      await page.getByTestId('services-detail-stop').click()
      await expect(page.getByTestId('services-detail-banner')).toBeVisible()
      await fits(page, 'service with a refusal banner')
      await page.getByTestId('services-description').fill(LONG)
      await fits(page, 'description being edited')
      await page.getByTestId('services-description').press('Escape')

      await page.getByTestId('services-more').click()
      await fits(page, 'More menu')
      await page.keyboard.press('Escape')
      await page.getByTestId('services-detail-restart-policy').locator('a').click()
      await fits(page, 'Restart menu')
      await page.keyboard.press('Escape')
      await page.getByTestId('services-detail-unregister').click()
      await expect(page.getByTestId('services-confirm')).toBeVisible()
      await fits(page, 'Unregister alert')
      await page.getByTestId('services-confirm-cancel').click()

      await page.getByTestId('services-detail-back').click()
      await page.getByRole('searchbox', { name: 'Search services' }).fill(`${LONG}zzz`)
      await expect(page.getByTestId('services-no-results')).toBeVisible()
      await fits(page, 'no matching services, with a long search')
      await page.getByRole('searchbox', { name: 'Search services' }).fill('')

      await page.getByTestId('services-register').click()
      await page.locator('#services-form-label').fill('a'.repeat(200))
      await page.locator('#services-form-program').fill(PATH)
      await page.locator('#services-form-args').fill(`--${LONG}\n${PATH}`)
      await page.locator('#services-form-description').fill(LONG)
      await page.locator('#services-form-workingDirectory').fill('relative/' + LONG)
      await page.locator('#services-form-environment').fill(`NAME_${LONG}=${LONG}`)
      await page.locator('#services-form-restartDelay').fill('9'.repeat(40))
      await page.locator('#services-form-label').focus()
      await page.locator('#services-form-program').focus()
      await fits(page, 'New Service sheet with long values and an error')
      await page.locator('#services-form-workingDirectory').fill('')
      await page.locator('#services-form-restartDelay').fill('')
      await page.getByTestId('services-form-register').click()
      await expect(page.getByTestId('services-form-banner')).toBeVisible()
      await fits(page, 'New Service sheet with a refusal banner')
      await page.getByTestId('services-form-cancel').click()
      await expect(page.getByTestId('services-discard')).toBeVisible()
      await fits(page, 'unsaved changes question')
      await page.getByTestId('services-discard-discard').click()
    })

    test('the empty, loading, failed and no-manager states fit the width', async ({ page }) => {
      for (const state of ['empty', 'loading', 'loadfail', 'nomanager']) {
        await page.goto(`/?state=${state}`)
        await expect(page.getByTestId('services-list')).toBeVisible()
        await fits(page, state)
      }
    })
  })
}
