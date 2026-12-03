/**
 * The Todos page in a headless browser, on the fake backend (the design's lists and todos, today 30 November 2026):
 * what unit tests of the state cannot see. The layout at each width, names and roles, focus in and out of the sheets
 * and the alert, the keyboard, Undo, the host's appearance, and an axe pass in both appearances.
 */
import AxeBuilder from '@axe-core/playwright'
import { expect, test, type Page } from '@playwright/test'

const open = async (page: Page, query = ''): Promise<void> => {
  await page.goto(`/${query}`)
  await expect(page.locator('.framework7-root')).toBeVisible()
}
const focusedInside = (page: Page, selector: string) => page.evaluate((s) => !!document.activeElement?.closest(s), selector)
const focusedTestId = (page: Page) => page.evaluate(() => document.activeElement?.closest('[data-testid]')?.getAttribute('data-testid') ?? null)
const listTitle = (page: Page) => page.locator('.todos-col-list .title-large-text')

test.describe('layout', () => {
  test('wide: Lists, todos and the todo side by side, the open row and card current', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await expect(page.getByTestId('todos-sidebar')).toBeVisible()
    await expect(listTitle(page)).toHaveText('Today')
    await expect(page.getByTestId('todos-count')).toHaveText('4 Todos')
    await expect(page.getByRole('button', { name: 'Today, 4 todos' })).toHaveAttribute('aria-current', 'true')
    // Today goes by day: the overdue passport first, its day told as overdue
    await expect(page.getByTestId('todos-open-2')).toContainText('27 Nov 2026, overdue')
    await page.getByTestId('todos-open-1').click()
    await expect(page.getByTestId('todos-open-1')).toHaveAttribute('aria-current', 'true')
    await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue('Call the dentist')
    await expect(page.getByRole('textbox', { name: 'Notes' })).toHaveValue('Ask about the Thursday slot')
    await expect(page.getByRole('switch', { name: 'Flagged' })).toBeChecked()
    await expect(page.getByTestId('todos-detail-list')).toContainText('Reminders')
  })

  test('in between: Lists is behind a button and opens over the todos', async ({ page }) => {
    await page.setViewportSize({ width: 834, height: 900 })
    await open(page)
    const show = page.getByRole('button', { name: 'Show Lists' })
    await expect(show).toBeVisible()
    await show.click()
    await page.getByTestId('todos-list-3').locator('a').click()
    await expect(listTitle(page)).toHaveText('Work')
    await expect(page.getByTestId('todos-count')).toHaveText('3 Todos')
  })

  test('narrow: a stack that starts on Lists, with back buttons named for where they go', async ({ page }) => {
    await page.setViewportSize({ width: 393, height: 852 })
    await open(page)
    await expect(page.getByTestId('todos-lists')).toBeVisible()
    await page.getByTestId('todos-list-2').locator('a').click()
    await expect(listTitle(page)).toHaveText('Groceries')
    await page.getByTestId('todos-open-3').click()
    await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue('Milk')
    await page.getByRole('button', { name: 'Back to Groceries' }).click()
    await page.getByRole('button', { name: 'Back to Lists' }).click()
    await expect(page.getByTestId('todos-lists')).toBeVisible()
  })

  test('empty, no lists, loading and a failed load each say what happened', async ({ page }) => {
    await open(page, '?state=empty')
    await expect(page.getByTestId('todos-empty')).toContainText('No Todos')
    await page.getByTestId('todos-list-1').locator('a').click()
    await expect(page.getByTestId('todos-empty')).toContainText('Type one below.')
    await open(page, '?state=nolists')
    await expect(page.getByTestId('todos-no-lists')).toHaveText('Add a list to keep todos in.')
    await expect(page.getByTestId('todos-empty')).toContainText('No Lists')
    await expect(page.getByTestId('todos-new-input')).toBeHidden()
    await open(page, '?state=slow')
    await expect(page.getByTestId('todos-loading')).toContainText('Loading todos')
    await open(page, '?state=loadfail')
    await expect(page.getByTestId('todos-window-failure')).toContainText('Todos Didn’t Load')
    await expect(page.getByTestId('todos-window-failure').getByRole('button', { name: 'Try Again' })).toBeVisible()
  })

  test('the page follows the host’s appearance', async ({ page }) => {
    await open(page, '?theme=dark')
    await expect(page.locator('html')).toHaveClass(/\bdark\b/)
    await open(page, '?theme=light')
    await expect(page.locator('html')).not.toHaveClass(/\bdark\b/)
  })
})

test.describe('changes', () => {
  test('Return adds a todo where the field says; a too-long title says why', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    const field = page.getByRole('textbox', { name: 'New Todo in Reminders' })
    await expect(page.getByRole('button', { name: 'Add todo' })).toHaveAttribute('aria-disabled', 'true')
    await field.fill('x'.repeat(501))
    await expect(page.getByTestId('todos-draft-error')).toHaveText('Use 500 characters or fewer.')
    await expect(field).toHaveAttribute('aria-invalid', 'true')
    await field.fill('Buy stamps')
    await field.press('Enter')
    await expect(field).toHaveValue('')
    await expect(page.getByTestId('todos-count')).toHaveText('5 Todos')
    await expect(page.locator('.todos-col-list .todo').filter({ hasText: 'Buy stamps' })).toContainText(/Reminders\s*·\s*Today/)
  })

  test('the checkbox is a 44-point target, named for the todo, and Space ticks it off', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    const check = page.getByRole('checkbox', { name: 'Mark Milk done' })
    const box = await page.locator('.todos-col-list .todo .check').first().boundingBox()
    expect(box?.width).toBeGreaterThanOrEqual(44)
    expect(box?.height).toBeGreaterThanOrEqual(44)
    await check.focus()
    await page.keyboard.press('Space')
    await expect(page.getByTestId('todos-count')).toHaveText('3 Todos')
    await page.getByTestId('todos-smart-completed').click()
    await expect(page.getByRole('checkbox', { name: 'Mark Milk not done' })).toBeChecked()
    // and with the pointer: the box itself takes the click
    await page.getByRole('checkbox', { name: 'Mark Milk not done' }).click()
    await expect(page.getByRole('checkbox', { name: 'Mark Milk not done' })).toHaveCount(0)
  })

  test('the Flagged switch takes a click and keeps the change; a row and the switch read without icon names', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-smart-all').click()
    await page.getByTestId('todos-open-4').click()
    const flag = page.getByRole('switch', { name: 'Flagged' })
    await expect(flag).not.toBeChecked()
    await flag.click()
    await expect(flag).toBeChecked()
    await expect(page.getByTestId('todos-row-4')).toContainText('Flagged')
    await expect(page.getByRole('link', { name: 'Reminders 2' })).toBeVisible()
  })

  test('Delete Todo goes at once and offers Undo; ⌘Z puts it back', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-open-3').click()
    await page.getByTestId('todos-detail-delete').click()
    await expect(page.getByTestId('todos-count')).toHaveText('3 Todos')
    await expect(page.getByTestId('todos-toast')).toContainText('Deleted “Milk”')
    await expect(page.getByTestId('todos-announce')).toHaveText('Deleted “Milk”. Undo available.')
    await expect(page.getByTestId('todos-none-selected')).toBeVisible()
    await page.getByTestId('todos-sidebar').click({ position: { x: 5, y: 5 } })
    await page.keyboard.press('ControlOrMeta+z')
    await expect(page.getByTestId('todos-count')).toHaveText('4 Todos')
    await expect(page.getByTestId('todos-announce')).toHaveText('Restored “Milk”.')
  })

  test('a refused change shows the banner with Retry, and the typed text stays', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page, '?state=fail')
    const field = page.getByRole('textbox', { name: 'New Todo in Reminders' })
    await field.fill('Buy stamps')
    await field.press('Enter')
    await expect(page.getByRole('alert')).toContainText('The host didn’t answer, so your change wasn’t saved.')
    await expect(field).toHaveValue('Buy stamps')
    await page.getByRole('button', { name: 'Retry' }).click()
    await expect(page.getByTestId('todos-banner')).toHaveCount(0)
  })
})

test.describe('focus and the keyboard', () => {
  test('New List: focus in the name, kept in the sheet, back to New List; a taken name is refused; Return adds', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-new-list').click()
    const sheet = page.locator('.todos-list-sheet')
    await expect(sheet).toHaveAttribute('aria-modal', 'true')
    await expect(sheet).toHaveAttribute('role', 'dialog')
    const name = page.getByRole('textbox', { name: 'Name' })
    await expect(name).toBeFocused()
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press('Tab')
      expect(await focusedInside(page, '.todos-list-sheet')).toBe(true)
    }
    await page.keyboard.press('Escape')
    await expect(sheet).not.toHaveClass(/modal-in/)
    await expect.poll(() => focusedTestId(page)).toBe('todos-new-list')

    await page.keyboard.press('Enter')
    await expect(name).toBeFocused()
    await name.fill('groceries')
    await expect(page.getByTestId('todos-sheet-footer')).toHaveText('There is a list named “Groceries” already. Choose another name.')
    await expect(name).toHaveAttribute('aria-invalid', 'true')
    await expect(page.getByRole('button', { name: 'Add', exact: true })).toHaveAttribute('aria-disabled', 'true')
    // the next colour is chosen: after four lists, green
    await expect(page.getByRole('radio', { name: 'Green' })).toBeChecked()
    await name.fill('Garden')
    await page.getByRole('radio', { name: 'Brown' }).check()
    await name.press('Enter')
    await expect(listTitle(page)).toHaveText('Garden')
  })

  test('Due: quick days and the calendar from the keyboard, Escape keeps nothing, Save keeps the day', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-smart-all').click()
    await page.getByTestId('todos-open-4').click()
    await page.getByTestId('todos-detail-due').locator('a').click()
    const sheet = page.locator('.todos-due-sheet')
    await expect(sheet).toHaveClass(/modal-in/)
    await expect.poll(() => focusedInside(page, '.todos-due-sheet')).toBe(true)
    await expect(page.getByRole('button', { name: 'Clear Date' })).toHaveAttribute('aria-disabled', 'true')
    await page.getByRole('button', { name: /^Tomorrow/ }).click()
    await expect(page.getByRole('button', { name: /^Tomorrow/ })).toHaveAttribute('aria-pressed', 'true')
    await page.keyboard.press('Escape')
    await expect(sheet).not.toHaveClass(/modal-in/)
    await expect(page.getByTestId('todos-detail-due')).toContainText('None')

    await page.getByTestId('todos-detail-due').locator('a').click()
    const day = page.getByRole('button', { name: 'Thursday, 3 December 2026' })
    await page.getByRole('button', { name: 'Next month' }).click()
    await day.focus()
    await page.keyboard.press('Enter')
    await expect(day).toHaveAttribute('aria-pressed', 'true')
    await page.getByTestId('todos-due-save').click()
    await expect(sheet).not.toHaveClass(/modal-in/)
    await expect(page.getByTestId('todos-detail-due')).toContainText('3 Dec 2026')
  })

  test('Delete List: Cancel first, Escape cancels and focus goes back to More; Delete shows All', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-list-4').locator('a').click()
    await page.getByRole('button', { name: 'More for list' }).click()
    await expect(page.getByTestId('todos-menu')).toHaveClass(/modal-in/)
    await page.getByTestId('todos-menu-delete-list').locator('a').click()
    const alert = page.getByRole('alertdialog', { name: 'Delete “Trip”?' })
    await expect(alert).toBeVisible()
    await expect(alert).toContainText('Its 2 todos will be deleted with it.')
    await expect(page.getByTestId('todos-confirm-cancel')).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(alert).toBeHidden()
    await expect.poll(() => focusedTestId(page)).toBe('todos-more')
    await page.keyboard.press('Enter')
    await page.getByTestId('todos-menu-delete-list').locator('a').click()
    await page.getByTestId('todos-confirm-delete').click()
    await expect(listTitle(page)).toHaveText('All')
    await expect(page.getByTestId('todos-list-4')).toHaveCount(0)
  })
})

test.describe('axe', () => {
  for (const theme of ['light', 'dark']) {
    test(`the window with a todo open, ${theme}`, async ({ page }) => {
      await page.setViewportSize({ width: 980, height: 640 })
      await open(page, `?theme=${theme}`)
      await page.getByTestId('todos-open-1').click()
      await page.waitForTimeout(400)
      const results = await new AxeBuilder({ page }).include('.framework7-root').analyze()
      expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
    })
  }

  test('the sheets and the alert', async ({ page }) => {
    await page.setViewportSize({ width: 980, height: 640 })
    await open(page)
    await page.getByTestId('todos-open-1').click()
    await page.getByTestId('todos-detail-due').locator('a').click()
    await expect(page.locator('.todos-due-sheet')).toHaveClass(/modal-in/)
    await page.waitForTimeout(300)
    let results = await new AxeBuilder({ page }).include('.todos-due-sheet').analyze()
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
    await page.getByTestId('todos-due-cancel').click()
    await page.getByTestId('todos-new-list').click()
    await expect(page.locator('.todos-list-sheet')).toHaveClass(/modal-in/)
    await page.waitForTimeout(300)
    results = await new AxeBuilder({ page }).include('.todos-list-sheet').analyze()
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
  })
})
