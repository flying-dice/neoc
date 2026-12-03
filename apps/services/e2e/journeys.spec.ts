/**
 * Services key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window,
 * and its Luau backend, which manages services through `vnd:service_manager`. The manager it reaches is a mock one: the
 * host of these specs is started with `NEOC_SERVICE_MANAGER=mock` (e2e/host/start.ts), so no journey touches a service
 * of whoever runs them, and they run the same on a machine whose service manager is systemd, launchd or none.
 *
 * The page is built with Framework7: the window opens wide (980 by 640), so the filters, the services and the open
 * service are side by side. A service is registered in a form sheet, and unregistered after an alert.
 *
 * The mock has services that "other programs" registered (`mock-nginx`, `mock-cups`, `mock-locked`, which the host may not
 * change, and `mock-broken`, which cannot be started). The journeys run one after another on the shared host, and each
 * leaves what it registered gone.
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { expect, expectNoOverflow, frameOf, openDesktop, openFromHome, resizeWindow, test, windowOf } from '../../../e2e/fixtures'
import { callTool } from '../../../e2e/host/pair'

const ID = 'services'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
/** A field of the New Service form, by the draft's key. */
const field = (page: Page, name: string): Locator => frame(page).locator(`#services-form-${name}`)
/** A service's row: a tap opens it. */
const item = (page: Page, label: string): Locator => part(page, `item-${label}`).locator('a.item-link')
const rows = (page: Page): Locator => frame(page).locator('[data-testid^="services-item-"]')
const sheet = (page: Page): Locator => frame(page).locator('.services-sheet')
/** A program that is there on every platform, for a service that is registered and never run. */
const PROGRAM = process.platform === 'win32' ? 'C:\\Windows\\System32\\cmd.exe' : '/bin/sh'

test.describe.configure({ mode: 'serial' })

/** Unregister the open service, answering the question. */
async function unregister(page: Page): Promise<void> {
  await part(page, 'detail-unregister').click()
  await part(page, 'confirm-unregister').click()
  await expect(part(page, 'confirm')).toHaveCount(0)
}

async function openServices(page: Page): Promise<void> {
  await openDesktop(page, { open: [ID] })
  await expect(part(page, 'summary')).toBeVisible()
}

test.describe('Services journeys', () => {
  test('SV1: open Services from the home screen and see what other programs registered', async ({ page }) => {
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(part(page, 'app')).toBeVisible()
    await expect(item(page, 'mock-nginx')).toContainText('Running')
    await expect(item(page, 'mock-cups')).toContainText('Stopped')
    await expect(item(page, 'mock-broken')).toContainText('Failed')
    // a filter shows the services in one state, and the summary says how many
    await part(page, 'filter-failed').locator('a').click()
    await expect(rows(page)).toHaveCount(1)
    await expect(item(page, 'mock-broken')).toBeVisible()
    await part(page, 'filter-all').locator('a').click()
    // the search narrows the list
    await frame(page).getByRole('searchbox', { name: 'Search services' }).fill('print')
    await expect(rows(page)).toHaveCount(1)
    await expect(item(page, 'mock-cups')).toBeVisible()
    await frame(page).getByRole('searchbox', { name: 'Search services' }).fill('')
  })

  test('SV2: register a service, start it, look at it, stop it and unregister it', async ({ page }) => {
    await openServices(page)
    await part(page, 'register').click()
    await field(page, 'label').fill('e2e-app')
    await field(page, 'program').fill(PROGRAM)
    await field(page, 'environment').fill('GREETING=hello world\nMODE=e2e')
    await field(page, 'restartDelay').fill('3')
    await part(page, 'form-register').click()
    await expect(sheet(page)).not.toHaveClass(/modal-in/)
    // registered and open, and not started (decision 006)
    await expect(part(page, 'detail-name')).toHaveText('e2e-app')
    // what was typed is what the manager has
    await expect(part(page, 'detail-environment-value')).toContainText('GREETING=hello world')
    await expect(part(page, 'detail-environment-value')).toContainText('MODE=e2e')
    await expect(part(page, 'detail-state')).toContainText('Stopped')
    await expect(part(page, 'detail-program-value')).toHaveText(PROGRAM)

    await part(page, 'detail-start').click()
    await expect(part(page, 'detail-state')).toContainText('Running')
    await expect(item(page, 'e2e-app')).toContainText('Running')

    // it is the host's, not the page's: a window opened again reads the same
    await openDesktop(page, { open: [ID] })
    await item(page, 'e2e-app').click()
    await expect(part(page, 'detail-state')).toContainText('Running')

    await part(page, 'detail-stop').click()
    await expect(part(page, 'detail-state')).toContainText('Stopped')
    await unregister(page)
    await expect(item(page, 'e2e-app')).toHaveCount(0)
  })

  test('SV3: a service the operating system will not let the host change says so, and stays as it was', async ({ page }) => {
    await openServices(page)
    await item(page, 'mock-locked').click()
    await expect(part(page, 'detail-state')).toContainText('Running')
    await part(page, 'detail-stop').click()
    await expect(part(page, 'detail-banner')).toHaveAttribute('data-status', 'denied')
    await expect(part(page, 'detail-banner')).toContainText('Not Allowed')
    await expect(part(page, 'detail-banner')).toContainText('administrator rights')
    await expect(part(page, 'detail-state')).toContainText('Running')
    // it cannot be removed either, and the question was asked first
    await unregister(page)
    await expect(part(page, 'detail-banner')).toHaveAttribute('data-status', 'denied')
    await expect(item(page, 'mock-locked')).toBeVisible()
  })

  test('SV4: a service that cannot start says it failed', async ({ page }) => {
    await openServices(page)
    await item(page, 'mock-broken').click()
    await part(page, 'detail-start').click()
    await expect(part(page, 'detail-banner')).toHaveAttribute('data-status', 'failed')
    await expect(part(page, 'detail-state')).toContainText('Failed')
  })

  test('SV5: what cannot be registered is said at the form, which keeps what was typed', async ({ page }) => {
    await openServices(page)
    await part(page, 'register').click()
    await expect(part(page, 'form-register')).toHaveAttribute('aria-disabled', 'true')
    // the first field has the focus when the form opens; Escape with nothing typed leaves at once, and Register has the focus again
    await expect(field(page, 'label')).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(sheet(page)).not.toHaveClass(/modal-in/)
    await expect(part(page, 'register')).toBeFocused()
    await part(page, 'register').click()
    await field(page, 'label').fill('e2e-bad')
    await field(page, 'program').fill('relative/program')
    // judged when the field is left: one sentence under the group, the field marked, Register still off
    await field(page, 'description').focus()
    await expect(part(page, 'form-service-footer')).toHaveText('Use the full path of the program, like /usr/local/bin/sync.')
    await expect(field(page, 'program')).toHaveAttribute('aria-invalid', 'true')
    await expect(part(page, 'form-register')).toHaveAttribute('aria-disabled', 'true')
    await expect(field(page, 'label')).toHaveValue('e2e-bad')
    await expect(item(page, 'e2e-bad')).toHaveCount(0)
    // Cancel with something typed asks first: Escape keeps editing, Discard Changes leaves
    await part(page, 'form-cancel').click()
    await expect(part(page, 'discard')).toHaveClass(/modal-in/)
    await page.keyboard.press('Escape')
    await expect(part(page, 'discard')).not.toHaveClass(/modal-in/)
    await expect(field(page, 'label')).toHaveValue('e2e-bad')
    await part(page, 'form-cancel').click()
    await part(page, 'discard-discard').click()
    await expect(sheet(page)).not.toHaveClass(/modal-in/)
  })

  test('SV6: a setting is changed and the rest of the service is left as it was', async ({ page }) => {
    await openServices(page)
    await item(page, 'mock-cups').click()
    await expect(part(page, 'detail-autostart')).not.toBeChecked()
    await part(page, 'detail-autostart').click()
    await expect(part(page, 'detail-autostart')).toBeChecked()
    await expect(part(page, 'detail-program-value')).toHaveText('/usr/sbin/mock-cups')
    await expect(part(page, 'detail-state')).toContainText('Stopped')
    // the host keeps it
    await openDesktop(page, { open: [ID] })
    await item(page, 'mock-cups').click()
    await expect(part(page, 'detail-autostart')).toBeChecked()
    await part(page, 'detail-autostart').click()
    await expect(part(page, 'detail-autostart')).not.toBeChecked()
  })

  test('SV7: an agent sees the services and how they are doing', async ({ page }) => {
    await openServices(page)
    const listed = JSON.parse(await callTool(`${ID}__list_services`, {})) as { manager: string; services: { label: string; state: string }[] }
    expect(listed.manager).toBe('mock')
    expect(listed.services.find((s) => s.label === 'mock-nginx')?.state).toBe('running')
    const failed = JSON.parse(await callTool(`${ID}__list_services`, { state: 'failed' })) as { services: { label: string }[] }
    expect(failed.services.map((s) => s.label)).toContain('mock-broken')
    expect(failed.services.map((s) => s.label)).not.toContain('mock-nginx')
  })

  test('SV8: the smallest window is a stack: the filters, the list, and a service one push away', async ({ page }) => {
    await openServices(page)
    await resizeWindow(page, ID, 100, 100)
    const win = (await windowOf(page, ID).boundingBox())!
    expect(Math.round(win.width), 'the minimum width of the contract').toBe(360)
    expect(Math.round(win.height), 'the minimum height of the contract').toBe(420)
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    await part(page, 'filter-all').locator('a').click()
    await item(page, 'mock-nginx').click()
    await expect(part(page, 'detail-name')).toHaveText('mock-nginx')
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    await part(page, 'detail-back').click()
    await expect(part(page, 'list')).toBeVisible()
  })
})
