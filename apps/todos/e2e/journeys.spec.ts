/**
 * Todos key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window, and
 * its Luau backend, which keeps the lists and the todos in the app's database and offers them to agents as tools.
 *
 * The page is built with Framework7: the window opens wide (980 by 640), so Lists, the todos and the open todo are side
 * by side. A todo's notes, day and flag are set in its details (the day in the Due sheet), a list is added in the New
 * List sheet, and a list is deleted after an alert.
 *
 * The todos live on the shared host, so each test names its own (a title no other run has) and finds them by that name.
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { chooseLayout, expect, expectNoOverflow, frameOf, openDesktop, openFromHome, resizeWindow, test, windowOf } from '../../../e2e/fixtures'
import { callTool } from '../../../e2e/host/pair'

const ID = 'todos'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
const newTodo = (page: Page): Locator => part(page, 'new-input')
/** The name of the list shown, the large title of the todos column. */
const title = (page: Page): Locator => frame(page).locator('.todos-col-list .title-large-text')

let serial = 0
const unique = (what: string): string => `${what} ${Date.now().toString(36)}-${++serial}`

/** A todo's row in the todos column, found by its title. */
const row = (page: Page, text: string): Locator => frame(page).locator('.todos-col-list [data-testid^="todos-row-"]').filter({ hasText: text })
/** Its checkbox, named for it (`Mark Buy milk done`). */
const check = (page: Page, text: string): Locator => row(page, text).getByRole('checkbox')
/** A list of the person's own in the Lists column, found by its name. */
const listRow = (page: Page, name: string): Locator => frame(page).locator('[data-testid^="todos-list-"]').filter({ hasText: name })

async function openTodos(page: Page): Promise<void> {
  await openDesktop(page, { open: [ID] })
  await expect(frame(page).locator('.todos-app')).toBeVisible()
  await expect(part(page, 'smart-today')).toBeVisible()
}

const SMART = { today: 'Today', scheduled: 'Scheduled', all: 'All', flagged: 'Flagged', completed: 'Completed' } as const

/** Show a smart list, and wait until it is the one in front. */
async function show(page: Page, smart: keyof typeof SMART): Promise<void> {
  await part(page, `smart-${smart}`).click()
  await expect(title(page)).toHaveText(SMART[smart])
}

async function add(page: Page, text: string): Promise<void> {
  await newTodo(page).fill(text)
  await newTodo(page).press('Enter')
  await expect(row(page, text)).toBeVisible()
}

/** Open a todo's details. */
async function details(page: Page, text: string): Promise<void> {
  await row(page, text).locator('[data-testid^="todos-open-"]').click()
  await expect(part(page, 'detail-title')).toHaveValue(text)
}

/** A list of its own for a journey, added in the New List sheet and shown as soon as it is added. */
async function addList(page: Page, name: string): Promise<void> {
  await part(page, 'new-list').click()
  await frame(page).locator('#todos-sheet-name').fill(name)
  await part(page, 'sheet-add').click()
  await expect(title(page)).toHaveText(name)
}

test.describe('Todos journeys', () => {
  test('TD1: open Todos from the Home Screen and see the lists', async ({ page }) => {
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(windowOf(page, ID)).toBeVisible()
    for (const smart of Object.keys(SMART)) await expect(part(page, `smart-${smart}`)).toBeVisible()
    await expect(listRow(page, 'Reminders')).toBeVisible()
    await expect(title(page)).toHaveText('Today')
  })

  test('TD2: add a todo, tick it off, find it among the completed and bring it back', async ({ page }) => {
    const text = unique('Buy milk')
    await openTodos(page)
    await show(page, 'all')
    await add(page, text)
    await expect(newTodo(page)).toHaveValue('') // ready for the next
    await check(page, text).click()
    await expect(row(page, text)).toHaveCount(0)
    await show(page, 'completed')
    await expect(check(page, text)).toBeChecked()
    await check(page, text).click()
    await expect(row(page, text)).toHaveCount(0)
    await show(page, 'all')
    await expect(check(page, text)).not.toBeChecked()
  })

  test('TD3: give a todo a day, notes and a flag; Today and Flagged gather it', async ({ page }) => {
    const text = unique('Call the dentist')
    await openTodos(page)
    await show(page, 'all')
    await add(page, text)
    await details(page, text)
    await part(page, 'detail-due').locator('a').click()
    await part(page, 'due-today').click()
    await part(page, 'due-save').click()
    await expect(part(page, 'detail-due')).toContainText('Today')
    await part(page, 'detail-notes').fill('Ask for a morning')
    await part(page, 'detail-notes').press('Tab')
    await part(page, 'detail-flag').click()
    await expect(part(page, 'detail-flag')).toBeChecked()
    await expect(row(page, text)).toContainText('Flagged')
    await show(page, 'today')
    await expect(row(page, text)).toContainText('Ask for a morning')
    await show(page, 'flagged')
    await expect(row(page, text)).toBeVisible()
    // the day is taken away again: Today lets go of it
    await details(page, text)
    await part(page, 'detail-due').locator('a').click()
    await part(page, 'due-clear').click()
    await part(page, 'due-save').click()
    await expect(part(page, 'detail-due')).toContainText('None')
    await show(page, 'today')
    await expect(row(page, text)).toHaveCount(0)
  })

  test('TD4: rename a todo in its details; the list follows', async ({ page }) => {
    const text = unique('Water the plants')
    const renamed = `${text}, and the herbs`
    await openTodos(page)
    await show(page, 'all')
    await add(page, text)
    await details(page, text)
    await part(page, 'detail-title').fill(renamed)
    await part(page, 'detail-title').press('Enter')
    await expect(row(page, renamed)).toBeVisible()
    // the backend has it: another list, then All again, shows the new title
    await show(page, 'completed')
    await show(page, 'all')
    await expect(row(page, renamed)).toBeVisible()
  })

  test('TD5: a list of its own: add it, fill it, and delete it with its todos', async ({ page }) => {
    const list = unique('Groceries')
    const text = unique('Bread')
    await openTodos(page)
    await addList(page, list)
    await expect(listRow(page, list).locator('a')).toHaveAttribute('aria-current', 'true')
    await add(page, text)
    await expect(listRow(page, list)).toContainText('1') // it counts what is still to do
    await part(page, 'more').click()
    await part(page, 'menu-delete-list').locator('a').click()
    await expect(part(page, 'confirm')).toContainText('Its 1 todo will be deleted with it.')
    await part(page, 'confirm-delete').click()
    await expect(listRow(page, list)).toHaveCount(0)
    await expect(title(page)).toHaveText('All')
    await expect(row(page, text)).toHaveCount(0)
  })

  test('TD6: an agent adds a todo and ticks it off; the open window follows', async ({ page }) => {
    const text = unique('From the agent')
    await openTodos(page)
    await show(page, 'all')
    await expect(row(page, text)).toHaveCount(0)
    // the agent calls the app's tools over MCP; a tool tells the open window with a notification: no reload, no click
    const added = JSON.parse(await callTool(`${ID}__add_todo`, { title: text, notes: 'Said the agent', flagged: true })) as { id: number; list: string }
    expect(added.list).toBe('Reminders')
    await expect(row(page, text)).toBeVisible()
    await expect(row(page, text)).toContainText('Flagged')
    expect(await callTool(`${ID}__list_todos`, {})).toContain(text)
    await callTool(`${ID}__complete_todo`, { id: added.id })
    await expect(row(page, text)).toHaveCount(0)
    expect(await callTool(`${ID}__list_todos`, { completed: true })).toContain(text)
  })

  test('TD7: delete a todo and undo it; close the window and come back: the todos are still there', async ({ page }) => {
    const text = unique('Remember me')
    await openTodos(page)
    await show(page, 'all')
    await add(page, text)
    await details(page, text)
    await part(page, 'detail-delete').click()
    await expect(row(page, text)).toHaveCount(0)
    await part(page, 'undo').click()
    await expect(row(page, text)).toBeVisible()
    await chooseLayout(page, ID, 'close')
    await expect(windowOf(page, ID)).toHaveCount(0)
    await openFromHome(page, ID)
    await show(page, 'all')
    await expect(row(page, text)).toBeVisible()
  })

  test('TD8: the Todos window at its smallest still works', async ({ page }) => {
    const text = unique('In a small window')
    await openTodos(page)
    await resizeWindow(page, ID, 100, 100)
    const win = (await windowOf(page, ID).boundingBox())!
    expect(Math.round(win.width), 'the minimum width of the contract').toBe(360)
    expect(Math.round(win.height), 'the minimum height of the contract').toBe(420)
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    // under 700 wide the columns are a stack: Lists first, a list picked shows its todos, Back returns to Lists
    await expect(part(page, 'smart-all')).toBeVisible()
    await show(page, 'all')
    await expect(part(page, 'smart-all')).toBeHidden()
    await add(page, text)
    await expect(newTodo(page)).toBeInViewport()
    await part(page, 'list-back').click()
    await expect(part(page, 'smart-all')).toBeVisible()
  })
})
