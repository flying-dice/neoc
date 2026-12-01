/**
 * The Skills page in a headless browser, on the fake backend: what unit tests of the state cannot see. The layout at
 * each width, the states, names and roles, focus in the sheets and the editor, the alert and the menus, the keyboard
 * the kit supports, and the host's appearance. The page is uikit-lit views, so it is driven as an XCUITest drives a
 * UIKit app: by accessibility roles and names.
 */
import { expect, test, type Locator, type Page } from '@playwright/test'

const open = async (page: Page, query = ''): Promise<void> => {
  await page.goto(`/${query}`)
  await expect(page.locator('ui-window')).toBeVisible()
}
/** A skill's row in the list, by its name (rows are named "name, description"). */
const row = (page: Page, name: string): Locator => page.getByRole('list', { name: 'Skills' }).getByRole('listitem', { name: new RegExp(`^${name}(,|$)`) })
/** A navigation bar showing `title` (its items are slotted in from the controller, so they are found on the page). */
const bar = (page: Page, title: string): Locator => page.getByRole('navigation').filter({ hasText: new RegExp(`^\\s*${title}`) }).locator('visible=true')
/** A bar button or alert button by its name, among the visible ones. */
const button = (page: Page, name: string): Locator => page.getByRole('button', { name, exact: true }).locator('visible=true')
const libraryRow = (page: Page, text: string): Locator => page.getByRole('listitem').filter({ hasText: new RegExp(`^\\s*${text}\\s*\\d+\\s*$`) }).locator('visible=true')
const count = (page: Page): Locator => page.getByRole('heading', { name: /^\d+ skills?$/ })

test.describe('layout', () => {
  test('wide: Library, skills and the skill side by side, Preview then Source', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await expect(page.getByRole('list', { name: 'Library' })).toBeVisible()
    await expect(count(page)).toHaveText('7 skills')
    await expect(page.getByText('No Skill Selected')).toBeVisible()
    await row(page, 'code-review').click()
    await expect(bar(page, 'code-review')).toBeVisible()
    await expect(button(page, 'Edit')).toBeVisible()
    await expect(page.getByRole('listitem').filter({ hasText: 'Version' })).toContainText('v1.4.0')
    await expect(page.getByRole('tab', { name: 'Preview', selected: true })).toBeVisible()
    await page.getByRole('tab', { name: 'Source' }).click()
    await expect(page.getByText('name: code-review')).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Properties' })).toHaveCount(0)
  })

  test('in between: the Library is behind the sidebar button and a tag narrows the list', async ({ page }) => {
    await page.setViewportSize({ width: 834, height: 900 })
    await open(page)
    const show = button(page, 'Show Sidebar')
    await expect(show).toBeVisible()
    await show.click()
    await libraryRow(page, 'review').click()
    await expect(bar(page, 'review')).toBeVisible()
    await expect(count(page)).toHaveText('2 skills')
  })

  test('narrow: a stack, Library → skills → skill → file, and back again', async ({ page }) => {
    await page.setViewportSize({ width: 393, height: 852 })
    await open(page)
    await libraryRow(page, 'All Skills').click()
    await row(page, 'release-notes').click()
    await page.getByRole('listitem').filter({ hasText: /^\s*template\.md/ }).locator('visible=true').click()
    await expect(bar(page, 'template.md')).toBeVisible()
    await page.getByRole('navigation').filter({ hasText: 'template.md' }).getByRole('button').first().click()
    await expect(bar(page, 'release-notes')).toBeVisible()
    await page.getByRole('navigation').filter({ hasText: 'release-notes' }).getByRole('button').first().click()
    await expect(count(page)).toHaveText('7 skills')
  })

  test('empty, no results and a failed load each say what happened', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page, '?state=empty')
    await expect(page.getByText('No Skills', { exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Add Skill…' })).toBeVisible()
    await open(page, '?state=loadfail')
    await expect(page.getByText('Skills Didn’t Load').first()).toBeVisible()
    await expect(page.getByRole('button', { name: 'Try Again' }).first()).toBeVisible()
    await open(page)
    await page.getByRole('textbox', { name: 'Search' }).fill('zzz')
    await expect(page.getByText('No skill matches “zzz”.')).toBeVisible()
  })

  test('the page follows the host’s appearance', async ({ page }) => {
    await open(page, '?theme=dark')
    await expect(page.locator('ui-window')).toHaveJSProperty('userInterfaceStyle', 'dark')
    await open(page, '?theme=light')
    await expect(page.locator('ui-window')).toHaveJSProperty('userInterfaceStyle', 'light')
  })
})

test.describe('changes, focus and the keyboard', () => {
  test('New Skill: the name field takes the focus, a bad name is explained, Return adds and opens it', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await button(page, 'Add Skill').click()
    const name = page.getByRole('textbox', { name: 'Name' })
    await expect(name).toBeFocused()
    await name.fill('release notes')
    await expect(page.getByText('like release-notes.')).toBeVisible()
    await expect(button(page, 'Add')).toBeDisabled()
    await name.fill('triage')
    await page.keyboard.press('Enter')
    await expect(bar(page, 'triage')).toBeVisible()
    await expect(row(page, 'triage')).toBeVisible()
  })

  test('the editor: the text takes the focus, Cancel with changes asks, Keep Editing keeps them, ⌘S saves', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'code-review').click()
    await button(page, 'Edit').click()
    const text = page.getByRole('textbox', { name: 'Text of SKILL.md' })
    await expect(text).toBeFocused()
    await expect(button(page, 'Save')).toBeDisabled()
    await text.fill('# Code review\n\nRead it.\n')
    await expect(page.getByText('4 lines · 24 of 200,000 characters')).toBeVisible()
    await button(page, 'Cancel').click()
    await expect(page.getByText('You have unsaved changes to SKILL.md.')).toBeVisible()
    // At regular width the question is a popover with Discard Changes only: a tap outside keeps editing (UIKit).
    await page.mouse.click(700, 500)
    await expect(text).toHaveValue('# Code review\n\nRead it.\n')
    await text.focus()
    await page.keyboard.press('ControlOrMeta+s')
    await expect(text).toBeHidden()
    await expect(page.getByText('Read it.')).toBeVisible()
  })

  test('More and the delete alert: Cancel keeps the skill, Delete removes it', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'api-docs').click()
    await button(page, 'More for skill').click()
    await page.getByRole('menu').getByRole('button', { name: 'Delete Skill' }).click()
    await expect(page.getByText('Delete “api-docs”?')).toBeVisible()
    await button(page, 'Cancel').click()
    await expect(row(page, 'api-docs')).toBeVisible()
    await button(page, 'More for skill').click()
    await page.getByRole('menu').getByRole('button', { name: 'Delete Skill' }).click()
    await button(page, 'Delete').click()
    await expect(row(page, 'api-docs')).toHaveCount(0)
    await expect(page.getByText('No Skill Selected')).toBeVisible()
  })

  test('Copy says so', async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await row(page, 'code-review').click()
    await button(page, 'Copy').click()
    await expect(page.getByRole('status')).toHaveText('Copied')
    await expect(page.getByLabel('Copied')).toBeVisible()
    expect(await page.evaluate(() => navigator.clipboard.readText())).toContain('name: code-review')
  })
})
