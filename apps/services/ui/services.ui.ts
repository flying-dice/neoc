/**
 * The Services page in a headless browser, on the fake backend: what unit tests of the state cannot see. The layout at
 * each width, the designed states, names and roles, focus in and out of the sheet, the alert and the menus, the
 * keyboard, the host's appearance, and an axe pass in both appearances.
 */
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'

const open = async (page: Page, query = ''): Promise<void> => {
  await page.goto(`/${query}`)
  await expect(page.locator('.framework7-root')).toBeVisible()
}
const row = (page: Page, label: string) => page.getByTestId(`services-item-${label}`).locator('a.item-link')
const detailTitle = (page: Page) => page.locator('.services-col-detail .navbar .title')
const focusedInside = (page: Page, selector: string) => page.evaluate((s) => !!document.activeElement?.closest(s), selector)
const focusedTestId = (page: Page) => page.evaluate(() => document.activeElement?.closest('[data-testid]')?.getAttribute('data-testid') ?? null)

test.describe('layout', () => {
  test('wide: filters, services and the service side by side, at the design’s column widths', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await expect(page.getByTestId('services-sidebar')).toBeVisible()
    await expect(page.getByTestId('services-summary')).toHaveText('4 running of 10')
    // sidebar min(280, max(200, w × 0.286)) = 280; list min(340, max(280, w × 0.34)) = 333
    expect(Math.round((await page.getByTestId('services-sidebar').boundingBox())!.width)).toBe(280)
    expect(Math.round((await page.locator('.services-col-list').boundingBox())!.width)).toBe(333)
    await row(page, 'nginx').click()
    await expect(row(page, 'nginx')).toHaveAttribute('aria-current', 'true')
    await expect(detailTitle(page)).toHaveText('nginx')
    await expect(page.getByTestId('services-detail-state')).toHaveText('Running · Up 3 days')
    await expect(page.getByTestId('services-detail-program-value')).toHaveText('/usr/sbin/nginx')
    await expect(page.getByTestId('services-detail-environment-value')).toHaveText('TZ=UTCNGINX_ENV=production')
  })

  test('in between: the filters are behind a button and open over the list', async ({ page }) => {
    await page.setViewportSize({ width: 834, height: 900 })
    await open(page)
    expect(Math.round((await page.locator('.services-col-list').boundingBox())!.width)).toBe(284)
    await page.getByRole('button', { name: 'Show Filters' }).click()
    await page.getByTestId('services-filter-failed').locator('a').click()
    await expect(page.locator('.services-col-list .navbar .title')).toHaveText('Failed')
    await expect(page.getByTestId('services-summary')).toHaveText('1 service')
  })

  test('narrow: a stack with back buttons named for where they go', async ({ page }) => {
    await page.setViewportSize({ width: 393, height: 852 })
    await open(page)
    await page.getByTestId('services-filter-running').locator('a').click()
    await expect(page.getByTestId('services-summary')).toHaveText('4 services')
    await row(page, 'nginx').click()
    await page.getByRole('button', { name: 'Back to Running' }).click()
    await page.getByRole('button', { name: 'Back to Filters' }).click()
    await expect(page.getByTestId('services-filters')).toBeVisible()
  })

  test('the minimum window, 360 by 420: the service’s actions stay labelled', async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 420 })
    await open(page)
    await page.getByTestId('services-filter-all').locator('a').click()
    await row(page, 'nginx').click()
    await expect(page.getByTestId('services-detail-stop')).toContainText('Stop')
    await expect(page.getByTestId('services-detail-unregister')).toBeInViewport()
  })

  test('empty, loading, failed, no manager and no results each say what happened', async ({ page }) => {
    await open(page, '?state=empty')
    await expect(page.getByTestId('services-empty')).toContainText('No Services')
    await expect(page.getByTestId('services-empty').getByRole('button', { name: 'Register Service…' })).toBeVisible()
    await open(page, '?state=loading')
    await expect(page.getByTestId('services-loading')).toHaveText('Asking the service manager')
    await open(page, '?state=loadfail')
    await expect(page.getByTestId('services-failure')).toContainText('Services Didn’t Load')
    await expect(page.getByTestId('services-failure').getByRole('button', { name: 'Try Again' })).toBeVisible()
    await open(page, '?state=nomanager')
    await expect(page.getByTestId('services-no-manager')).toContainText('No Service Manager')
    await expect(page.getByTestId('services-register')).toHaveAttribute('aria-disabled', 'true')
    await open(page)
    await page.getByRole('searchbox', { name: 'Search services' }).fill('zzz')
    await expect(page.getByTestId('services-no-results')).toContainText('No service matches “zzz”.')
  })

  test('a refusal, a part-way refusal, a busy service and what the manager cannot do', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page, '?state=partial')
    await row(page, 'nginx').click()
    await page.getByTestId('services-detail-autostart').click()
    await expect(page.getByTestId('services-detail-banner')).toContainText('Not Allowed')
    await expect(page.getByTestId('services-detail-banner')).toContainText('Part of the change may already have been made')
    await expect(page.getByTestId('services-detail-autostart')).toBeChecked()
    await page.getByTestId('services-detail-banner').getByRole('button', { name: 'Dismiss' }).click()
    await expect(page.getByTestId('services-detail-banner')).toHaveCount(0)

    await open(page, '?state=slow')
    await row(page, 'nginx').click()
    await page.getByTestId('services-detail-stop').click()
    await expect(page.getByTestId('services-detail-state')).toHaveText('Waiting for the operating system')
    await expect(page.getByTestId('services-detail-restart')).toHaveAttribute('aria-disabled', 'true')
    await expect(page.getByTestId('services-detail-state')).toHaveText('Stopped · Stopped just now')

    await open(page, '?state=readonly')
    await row(page, 'nginx').click()
    await expect(page.getByTestId('services-settings-footer')).toHaveText('This service manager does not change these settings.')
    await expect(page.getByTestId('services-detail-autostart')).toBeDisabled()
    await open(page, '?state=unsupported')
    await row(page, 'nginx').click()
    await expect(page.getByTestId('services-detail-restart-value')).toHaveText('Not Supported')
    await expect(page.getByTestId('services-detail-user-value')).toHaveText('Not Supported')
    await open(page)
    await row(page, 'legacy-vpn').click()
    await expect(page.getByTestId('services-detail-autostart-value')).toHaveText('Not Available')
    await expect(page.getByTestId('services-detail-working-directory-value')).toHaveText('Not Available')
  })

  test('the page follows the host’s appearance', async ({ page }) => {
    await open(page, '?theme=dark')
    await expect(page.locator('html')).toHaveClass(/\bdark\b/)
    await open(page, '?theme=light')
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/)
  })
})

test.describe('focus and the keyboard', () => {
  test('the sheet takes the focus, keeps it, gives it back to Register; a problem is said when its field is left; Return registers', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByRole('button', { name: 'Register Service' }).click()
    const sheet = page.locator('.services-sheet')
    await expect(sheet).toHaveAttribute('aria-modal', 'true')
    await expect(sheet).toHaveAttribute('role', 'dialog')
    await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
    for (let i = 0; i < 14; i++) {
      await page.keyboard.press('Tab')
      expect(await focusedInside(page, '.services-sheet')).toBe(true)
    }
    await page.keyboard.press('Escape')
    await expect(sheet).not.toHaveClass(/modal-in/)
    await expect.poll(() => focusedTestId(page)).toBe('services-register')

    await page.keyboard.press('Enter')
    await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
    await page.getByRole('textbox', { name: 'Name' }).fill('nginx')
    await expect(page.getByTestId('services-form-service-footer')).toHaveText('The program is started with the full path and one argument per line.')
    await page.keyboard.press('Tab')
    await expect(page.getByTestId('services-form-service-footer')).toHaveText('A service called “nginx” is there already.')
    await expect(page.getByRole('textbox', { name: 'Name' })).toHaveAttribute('aria-invalid', 'true')
    await expect(page.getByTestId('services-form-register')).toHaveAttribute('aria-disabled', 'true')
    await page.getByRole('textbox', { name: 'Name' }).fill('report-mailer')
    await page.getByRole('textbox', { name: 'Program' }).fill('/usr/local/bin/report-mailer')
    await page.keyboard.press('Enter')
    await expect(detailTitle(page)).toHaveText('report-mailer')
    await expect(page.getByTestId('services-detail-state')).toContainText('Stopped')
  })

  test('Cancel with something typed asks; Escape keeps editing; Discard Changes leaves', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('services-register').click()
    await page.getByRole('textbox', { name: 'Name' }).fill('half')
    await page.getByTestId('services-form-cancel').click()
    await expect(page.getByTestId('services-discard')).toHaveClass(/modal-in/)
    await expect.poll(() => focusedInside(page, '.services-discard')).toBe(true)
    await page.keyboard.press('Escape')
    await expect(page.getByTestId('services-discard')).not.toHaveClass(/modal-in/)
    await expect(page.getByRole('textbox', { name: 'Name' })).toHaveValue('half')
    await page.getByTestId('services-form-cancel').click()
    await page.getByTestId('services-discard-discard').click()
    await expect(page.locator('.services-sheet')).not.toHaveClass(/modal-in/)
  })

  test('the alert takes the focus, Escape keeps the service, Unregister removes it', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'cron-reports').click()
    await page.getByTestId('services-detail-unregister').click()
    const alert = page.getByTestId('services-confirm')
    await expect(alert).toHaveAttribute('role', 'alertdialog')
    await expect(alert).toContainText('Unregister “cron-reports”?')
    await expect.poll(() => focusedInside(page, '.services-confirm')).toBe(true)
    await page.keyboard.press('Escape')
    await expect(alert).toHaveCount(0)
    await expect.poll(() => focusedTestId(page)).toBe('services-detail-unregister')
    await page.getByTestId('services-detail-unregister').click()
    await page.getByTestId('services-confirm-unregister').click()
    await expect(row(page, 'cron-reports')).toHaveCount(0)
    await expect(page.getByTestId('services-none-selected')).toBeVisible()
  })

  test('the switch, the Restart menu and the description work from the keyboard', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'nginx').click()
    const toggle = page.getByRole('checkbox', { name: 'Start Automatically' })
    await toggle.focus()
    await page.keyboard.press('Space')
    await expect(toggle).not.toBeChecked()
    await page.getByTestId('services-detail-restart-policy').locator('a').focus()
    await page.keyboard.press('Enter')
    await expect(page.getByTestId('services-restart-menu')).toHaveClass(/modal-in/)
    await page.getByTestId('services-restart-always').locator('a').click()
    await expect(page.getByTestId('services-detail-restart-value')).toHaveText('Always')
    const description = page.getByRole('textbox', { name: 'Description' })
    await description.fill('Edited here')
    await expect(page.getByTestId('services-description-save')).toBeVisible()
    await expect(page.getByTestId('services-settings-footer')).toHaveText('Return saves the description. Escape puts it back.')
    await description.press('Escape')
    await expect(description).toHaveValue('Web server and reverse proxy')
    await description.fill('Edited here')
    await description.press('Enter')
    await expect(row(page, 'nginx')).toContainText('Edited here')
  })

  test('⌘N opens New Service', async ({ page }) => {
    await open(page)
    await page.keyboard.press('ControlOrMeta+n')
    await expect(page.locator('.services-sheet')).toHaveClass(/modal-in/)
  })
})

test.describe('accessibility', () => {
  for (const theme of ['light', 'dark']) {
    test(`axe finds nothing on the window, the sheet and the alert (${theme})`, async ({ page }) => {
      await page.setViewportSize({ width: 980, height: 640 })
      await open(page, `?theme=${theme}`)
      await row(page, 'nginx').click()
      await page.waitForTimeout(400)
      const scan = async (): Promise<void> => {
        const result = await new AxeBuilder({ page }).include('.framework7-root').analyze()
        expect(result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => `${n.target.join(' ')} (${n.failureSummary ?? ''})`).join(', ')}`)).toEqual([])
      }
      await scan()
      await page.getByTestId('services-register').click()
      await page.waitForTimeout(500)
      await scan()
      await page.keyboard.press('Escape')
      await page.getByTestId('services-detail-unregister').click()
      await expect(page.getByTestId('services-confirm')).toHaveClass(/modal-in/)
      await page.waitForTimeout(1000)
      await scan()
    })
  }
})
