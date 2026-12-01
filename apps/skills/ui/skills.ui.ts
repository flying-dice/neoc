/**
 * The Skills page in a headless browser, on the fake backend: what unit tests of the state cannot see. The layout at
 * each width, names and roles, focus in and out of the sheets, the editor, the alert and the menus, the keyboard, the
 * host's appearance, and an axe pass in both appearances.
 */
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'

const open = async (page: Page, query = ''): Promise<void> => {
  await page.goto(`/${query}`)
  await expect(page.locator('.framework7-root')).toBeVisible()
}
const row = (page: Page, id: string) => page.getByTestId(`skills-skill-${id}`).locator('a.item-link')
const focusedInside = (page: Page, selector: string) => page.evaluate((s) => !!document.activeElement?.closest(s), selector)
const focusedTestId = (page: Page) => page.evaluate(() => document.activeElement?.closest('[data-testid]')?.getAttribute('data-testid') ?? null)

test.describe('layout', () => {
  test('wide: Library, skills and the skill side by side, the open row current', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await expect(page.getByTestId('skills-sidebar')).toBeVisible()
    await expect(page.getByTestId('skills-count')).toHaveText('7 skills')
    await row(page, 'code-review').click()
    await expect(row(page, 'code-review')).toHaveAttribute('aria-current', 'true')
    await expect(page.locator('.skills-col-detail .navbar .title')).toHaveText('code-review')
    await expect(page.getByTestId('skills-properties')).toContainText('v1.4.0')
    await expect(page.getByRole('button', { name: 'Preview', pressed: true })).toBeVisible()
    await page.getByRole('button', { name: 'Source' }).click()
    await expect(page.getByTestId('skills-source')).toContainText('name: code-review')
  })

  test('in between: the Library is behind a button and opens over the list', async ({ page }) => {
    await page.setViewportSize({ width: 834, height: 900 })
    await open(page)
    const show = page.getByRole('button', { name: 'Show Library' })
    await expect(show).toBeVisible()
    await show.click()
    await page.getByTestId('skills-tag-review').locator('a').click()
    await expect(page.locator('.skills-col-list .navbar .title')).toHaveText('review')
    await expect(page.getByTestId('skills-count')).toHaveText('2 skills')
  })

  test('narrow: a stack with back buttons named for where they go', async ({ page }) => {
    await page.setViewportSize({ width: 393, height: 852 })
    await open(page)
    await page.getByTestId('skills-library-all').locator('a').click()
    await row(page, 'release-notes').click()
    await page.getByTestId('skills-file-template.md').locator('a').click()
    await expect(page.getByRole('button', { name: 'Back to release-notes' })).toBeVisible()
    await page.getByRole('button', { name: 'Back to release-notes' }).click()
    await page.getByRole('button', { name: 'Back to All Skills' }).click()
    await page.getByRole('button', { name: 'Back to Skills' }).click()
    await expect(page.getByTestId('skills-library')).toBeVisible()
  })

  test('empty, no results and a failed load each say what happened', async ({ page }) => {
    await open(page, '?state=empty')
    await expect(page.getByTestId('skills-empty')).toContainText('No Skills')
    await open(page, '?state=loadfail')
    await expect(page.getByTestId('skills-failure')).toContainText('Skills Didn’t Load')
    await expect(page.getByTestId('skills-failure').getByRole('button', { name: 'Try Again' })).toBeVisible()
    await open(page)
    await page.getByRole('searchbox', { name: 'Search skills' }).fill('zzz')
    await expect(page.getByTestId('skills-no-results')).toContainText('No skill matches “zzz”.')
  })

  test('the page follows the host’s appearance', async ({ page }) => {
    await open(page, '?theme=dark')
    await expect(page.locator('html')).toHaveClass(/\bdark\b/)
    await open(page, '?theme=light')
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/)
  })
})

test.describe('focus and the keyboard', () => {
  test('a sheet takes the focus, keeps it, and gives it back to Add Skill; Return adds', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByRole('button', { name: 'Add Skill' }).click()
    const sheet = page.locator('.skills-sheet')
    await expect(sheet).toHaveAttribute('aria-modal', 'true')
    await expect(sheet).toHaveAttribute('role', 'dialog')
    await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press('Tab')
      expect(await focusedInside(page, '.skills-sheet')).toBe(true)
    }
    await page.keyboard.press('Escape')
    await expect(sheet).not.toHaveClass(/modal-in/)
    await expect.poll(() => focusedTestId(page)).toBe('skills-add')

    await page.keyboard.press('Enter')
    await page.getByRole('textbox', { name: 'Name' }).fill('release notes')
    await expect(page.getByTestId('skills-sheet-footer')).toContainText('like release-notes')
    await expect(page.getByRole('textbox', { name: 'Name' })).toHaveAttribute('aria-invalid', 'true')
    await expect(page.getByRole('button', { name: 'Add', exact: true })).toHaveAttribute('aria-disabled', 'true')
    await page.getByRole('textbox', { name: 'Name' }).fill('triage')
    await page.keyboard.press('Enter')
    await expect(page.locator('.skills-col-detail .navbar .title')).toHaveText('triage')
  })

  test('the editor: focus in the text, Cancel with changes asks, Escape keeps editing, ⌘S saves and returns focus to Edit', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'code-review').click()
    await page.getByRole('button', { name: 'Edit' }).click()
    const text = page.getByRole('textbox', { name: 'Text of SKILL.md' })
    await expect(text).toBeFocused()
    await expect(page.getByTestId('skills-editor-save')).toHaveAttribute('aria-disabled', 'true')
    await text.fill('# Code review\n\nRead it.\n')
    await expect(page.getByTestId('skills-editor-footer')).toHaveText('4 lines · 24 of 200,000 characters')
    await page.getByTestId('skills-editor-cancel').click()
    await expect(page.getByTestId('skills-discard')).toHaveClass(/modal-in/)
    await expect.poll(() => focusedInside(page, '.skills-discard')).toBe(true)
    await page.keyboard.press('Escape')
    await expect(page.getByTestId('skills-discard')).not.toHaveClass(/modal-in/)
    await expect(text).toHaveValue('# Code review\n\nRead it.\n')
    await page.keyboard.press('ControlOrMeta+s')
    await expect(page.locator('.skills-editor')).not.toHaveClass(/modal-in/)
    await expect(page.getByTestId('skills-markdown').first()).toContainText('Read it.')
    await expect.poll(() => focusedTestId(page)).toBe('skills-edit')
  })

  test('the More menu and the delete alert: Cancel first, Escape cancels, Delete removes the skill', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'api-docs').click()
    await page.getByRole('button', { name: 'More for skill' }).click()
    await expect(page.getByTestId('skills-menu')).toHaveClass(/modal-in/)
    await page.getByTestId('skills-menu-delete').locator('a').click()
    const alert = page.getByRole('alertdialog', { name: 'Delete “api-docs”?' })
    await expect(alert).toBeVisible()
    await expect(page.getByTestId('skills-confirm-cancel')).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(alert).toBeHidden()
    await expect.poll(() => focusedTestId(page)).toBe('skills-more')
    await page.keyboard.press('Enter')
    await page.getByTestId('skills-menu-delete').locator('a').click()
    await page.getByTestId('skills-confirm-delete').click()
    await expect(page.getByTestId('skills-skill-api-docs')).toHaveCount(0)
    await expect(page.getByTestId('skills-none-selected')).toBeVisible()
  })

  test('Copy says so, to the eye and to a screen reader', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await open(page)
    await row(page, 'code-review').click()
    await page.getByRole('button', { name: 'Copy' }).click()
    await expect(page.getByTestId('skills-announce')).toHaveText('Copied')
    await expect(page.locator('.skills-copied')).toContainText('Copied')
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain('name: code-review')
  })
})

test.describe('axe', () => {
  for (const theme of ['light', 'dark']) {
    test(`the window with a skill open, ${theme}`, async ({ page }) => {
      await page.setViewportSize({ width: 980, height: 640 })
      await open(page, `?theme=${theme}`)
      await row(page, 'code-review').click()
      await page.waitForTimeout(400)
      const results = await new AxeBuilder({ page }).include('.framework7-root').analyze()
      expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
    })
  }

  test('the editor and a sheet', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'code-review').click()
    await page.getByRole('button', { name: 'Edit' }).click()
    await expect(page.locator('.skills-editor')).toHaveClass(/modal-in/)
    let results = await new AxeBuilder({ page }).include('.skills-editor').analyze()
    expect(results.violations.map((v) => v.id)).toEqual([])
    await page.getByTestId('skills-editor-cancel').click()
    await expect(page.locator('.skills-editor')).not.toHaveClass(/modal-in/)
    await page.getByRole('button', { name: 'Add Skill' }).click()
    await expect(page.locator('.skills-sheet')).toHaveClass(/modal-in/)
    results = await new AxeBuilder({ page }).include('.skills-sheet').analyze()
    expect(results.violations.map((v) => v.id)).toEqual([])
  })
})
