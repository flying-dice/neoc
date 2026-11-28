/**
 * People journeys: Settings says who is signed in; the owner invites a person, whose code signs a new browser in as
 * them; that person can sign out, back to the pairing screen; and the owner deactivates them.
 */
import { expect, openDesktop, test } from '../../e2e/fixtures'

async function openPeople(page: import('@playwright/test').Page): Promise<void> {
  await openDesktop(page, { open: ['settings'] })
  await page.getByTestId('settings-pane-people').click()
  await expect(page.getByTestId('settings-people-name')).toBeVisible()
}

test.describe('People journeys', () => {
  test('S10: Settings says who is signed in: the owner, marked as you', async ({ page }) => {
    await openPeople(page)
    const name = await page.getByTestId('settings-people-name').inputValue()
    await expect(page.getByTestId('settings-profile')).toContainText(name)
    const me = page.locator('[data-testid^="settings-person-"]', { hasText: 'You' })
    await expect(me).toHaveCount(1)
    await expect(me).toContainText('Owner')
    // the owner cannot deactivate themselves, so it is not offered
    await expect(me.locator('[data-testid$="-deactivate"]')).toHaveCount(0)
  })

  test('S11: invite a person; their code signs a new browser in as them, they sign out, and the owner deactivates them', async ({
    page,
    browser
  }) => {
    const name = `Grace ${Math.random().toString(36).slice(2, 7)}`
    await openPeople(page)
    await page.getByTestId('settings-people-invite-name').fill(name)
    await page.getByTestId('settings-people-invite').click()
    await expect(page.getByTestId('settings-people-code')).toContainText(`Invitation for ${name}`)
    const code = (await page.getByTestId('settings-people-code-value').innerText()).trim()
    await page.getByTestId('settings-people-code-done').click()
    const row = page.locator('[data-testid^="settings-person-"]', { hasText: name }).first()
    await expect(row).toBeVisible()

    // the person's own browser: the code signs it in as them
    const theirs = await browser.newContext({ storageState: { cookies: [], origins: [] } })
    const other = await theirs.newPage()
    await other.goto('/')
    await other.getByTestId('pairing-code').fill(code)
    await other.getByTestId('pairing-submit').click()
    await expect(other.getByTestId('dock')).toBeVisible()
    await openPeople(other)
    await expect(other.getByTestId('settings-profile')).toContainText(name)
    await expect(other.getByTestId('settings-people-name')).toHaveValue(name)
    // not the owner: nothing only the owner may do
    await expect(other.getByTestId('settings-people-invite-name')).toHaveCount(0)

    // they sign out, and are back at the pairing screen
    await other.getByTestId('settings-people-sign-out').click()
    await other.getByTestId('settings-sign-out-alert-action-sign-out').click()
    await expect(other.getByTestId('pairing')).toBeVisible()
    await other.reload()
    await expect(other.getByTestId('pairing')).toBeVisible()
    await theirs.close()

    // the owner deactivates them, after being asked
    await row.locator('[data-testid$="-deactivate"]').click()
    await expect(page.getByTestId('settings-person-deactivate-alert')).toContainText(
      `Deactivate ${name}?`
    )
    await page.getByTestId('settings-person-deactivate-alert-action-deactivate').click()
    await expect(row).toContainText('Deactivated')
    await expect(row.locator('[data-testid$="-activate"]')).toBeVisible()
  })
})
