/**
 * Todos key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window, and
 * its Luau backend, which keeps the lists and the todos in the app's database and offers them to agents as tools.
 *
 * The todos live on the shared host, so each test names its own (a title no other run has) and finds them by that name.
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { chooseLayout, expect, expectNoOverflow, frameOf, openDesktop, openFromHome, resizeWindow, test, windowOf } from '../../../e2e/fixtures'
import { callTool } from '../../../e2e/host/pair'

const ID = 'todos'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
// the kit's text field holds the real input in its shadow tree
const newTodo = (page: Page): Locator => part(page, 'new-input').locator('input')
const newList = (page: Page): Locator => part(page, 'new-list-input').locator('input')

let serial = 0
const unique = (what: string): string => `${what} ${Date.now().toString(36)}-${++serial}`

/** A todo's row, found by its title: the check is named after it (`Complete: Buy milk`). */
const row = (page: Page, title: string): Locator =>
  frame(page)
    .locator('ui-row')
    .filter({ has: frame(page).getByRole('checkbox', { name: `: ${title}` }) })
const check = (page: Page, title: string): Locator => row(page, title).getByRole('checkbox')
/** The parts of a todo's details are rows under its own, and only one todo's details are open: they are found in the whole list. */
const DETAILS = new Set(['notes', 'due', 'no-due', 'flag', 'remove', 'added-by'])
const within = (page: Page, title: string, name: string): Locator => {
  const id = new RegExp(`^todos-item-\\d+-${name}$`)
  return DETAILS.has(name) ? frame(page).getByTestId(id) : row(page, title).getByTestId(id)
}
/** A list of the person's own in the sidebar, found by its name. */
const listRow = (page: Page, name: string): Locator => frame(page).locator('ui-row[data-testid^="todos-list-"]').filter({ hasText: name })

async function openTodos(page: Page): Promise<void> {
  await openDesktop(page, { open: [ID] })
  await expect(part(page, 'app')).toBeVisible()
  await expect(part(page, 'smart-today')).toBeVisible()
}

const SMART = { today: 'Today', scheduled: 'Scheduled', all: 'All', flagged: 'Flagged', completed: 'Completed' } as const

/** Show a smart list, and wait until it is the one in front. */
async function show(page: Page, smart: keyof typeof SMART): Promise<void> {
  await part(page, `smart-${smart}`).click()
  await expect(part(page, 'title')).toHaveText(SMART[smart])
}

async function add(page: Page, title: string): Promise<void> {
  await newTodo(page).fill(title)
  await newTodo(page).press('Enter')
  await expect(row(page, title)).toBeVisible()
}

/** A list of its own for a journey, shown as soon as it is added. */
async function addList(page: Page, name: string): Promise<void> {
  await newList(page).fill(name)
  await newList(page).press('Enter')
  await expect(part(page, 'title')).toHaveText(name)
}

/** Today where the app's client is, as the app writes a day. */
const today = (page: Page): Promise<string> =>
  frame(page)
    .locator('body')
    .evaluate(() => {
      const now = new Date()
      return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`
    })

test.describe('Todos journeys', () => {
  test('TD1: open Todos from the Dock and see the lists', async ({ page }) => {
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(windowOf(page, ID)).toBeVisible()
    for (const smart of Object.keys(SMART)) await expect(part(page, `smart-${smart}`)).toBeVisible()
    await expect(listRow(page, 'Reminders')).toBeVisible()
    await expect(part(page, 'title')).toHaveText('Today')
  })

  test('TD2: add a todo, tick it off, find it among the completed and bring it back', async ({ page }) => {
    const title = unique('Buy milk')
    await openTodos(page)
    await show(page, 'all')
    await add(page, title)
    await expect(newTodo(page)).toHaveValue('') // ready for the next
    await check(page, title).click()
    await expect(row(page, title)).toHaveCount(0)
    await show(page, 'completed')
    await expect(check(page, title)).toBeChecked()
    await check(page, title).click()
    await expect(row(page, title)).toHaveCount(0)
    await show(page, 'all')
    await expect(check(page, title)).not.toBeChecked()
  })

  test('TD3: give a todo a day, notes and a flag; Today and Flagged gather it', async ({ page }) => {
    const title = unique('Call the dentist')
    await openTodos(page)
    await show(page, 'all')
    await add(page, title)
    await within(page, title, 'details').click()
    await within(page, title, 'due').locator('input').fill(await today(page))
    await expect(within(page, title, 'due-label')).toHaveText('Today')
    await within(page, title, 'notes').locator('input').fill('Ask for a morning')
    await within(page, title, 'notes').locator('input').press('Tab')
    await within(page, title, 'flag').click()
    await expect(within(page, title, 'flag')).toHaveAttribute('checked', '')
    await expect(within(page, title, 'flagged-label')).toHaveText('Flagged')
    await show(page, 'today')
    await expect(row(page, title)).toBeVisible()
    await expect(within(page, title, 'notes-label')).toHaveText('Ask for a morning')
    await show(page, 'flagged')
    await expect(row(page, title)).toBeVisible()
    // the day is taken away again: Today lets go of it
    await within(page, title, 'details').click()
    await within(page, title, 'no-due').click()
    await expect(within(page, title, 'due-label')).toHaveCount(0)
    await show(page, 'today')
    await expect(row(page, title)).toHaveCount(0)
  })

  test('TD4: rename a todo by typing over its title', async ({ page }) => {
    const title = unique('Water the plants')
    const renamed = `${title}, and the herbs`
    await openTodos(page)
    await show(page, 'all')
    await add(page, title)
    // the row goes by the title the todo has until the new one is committed
    await within(page, title, 'title').locator('input').fill(renamed)
    await within(page, title, 'title').locator('input').press('Enter')
    await expect(row(page, renamed)).toBeVisible()
    // the backend has it: another list shows the new title
    await show(page, 'completed')
    await show(page, 'all')
    await expect(within(page, renamed, 'title').locator('input')).toHaveValue(renamed)
  })

  test('TD5: a list of its own: add it, fill it, and delete it with its todos', async ({ page }) => {
    const list = unique('Groceries')
    const title = unique('Bread')
    await openTodos(page)
    await addList(page, list)
    await expect(listRow(page, list)).toHaveAttribute('selected', '')
    await add(page, title)
    await expect(listRow(page, list)).toHaveAttribute('aria-label', `${list}, 1`) // it counts what is still to do
    await part(page, 'delete-list').click()
    await expect(part(page, 'confirm')).toContainText('Its todos are deleted with it.')
    await part(page, 'confirm-confirm').click()
    await expect(listRow(page, list)).toHaveCount(0)
    await expect(part(page, 'title')).toHaveText('All')
    await expect(row(page, title)).toHaveCount(0)
  })

  test('TD6: an agent adds a todo and ticks it off; the open window follows', async ({ page }) => {
    const title = unique('From the agent')
    await openTodos(page)
    await show(page, 'all')
    await expect(row(page, title)).toHaveCount(0)
    // the agent calls the app's tools over MCP; a tool tells the open window with a notification: no reload, no click
    const added = JSON.parse(await callTool(`${ID}__add_todo`, { title, notes: 'Said the agent', flagged: true })) as { id: number; list: string }
    expect(added.list).toBe('Reminders')
    await expect(row(page, title)).toBeVisible()
    await expect(within(page, title, 'flagged-label')).toBeVisible()
    expect(await callTool(`${ID}__list_todos`, {})).toContain(title)
    await callTool(`${ID}__complete_todo`, { id: added.id })
    await expect(row(page, title)).toHaveCount(0)
    expect(await callTool(`${ID}__list_todos`, { completed: true })).toContain(title)
  })

  test('TD7: close the window and come back: the todos are still there', async ({ page }) => {
    const title = unique('Remember me')
    await openTodos(page)
    await show(page, 'all')
    await add(page, title)
    await chooseLayout(page, ID, 'close')
    await expect(windowOf(page, ID)).toHaveCount(0)
    await openFromHome(page, ID)
    await show(page, 'all')
    await expect(row(page, title)).toBeVisible()
  })

  test('TD8: the Todos window at its smallest still works', async ({ page }) => {
    const title = unique('In a small window')
    await openTodos(page)
    await resizeWindow(page, ID, 100, 100)
    const win = (await windowOf(page, ID).boundingBox())!
    expect(Math.round(win.width), 'the minimum width of the contract').toBe(420)
    expect(Math.round(win.height), 'the minimum height of the contract').toBe(420)
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    // under 700 wide (the kit's split view) the lists and the todos are one column each: a list picked shows its todos, Back returns to the lists
    await expect(part(page, 'smart-all')).toBeVisible()
    await expect(part(page, 'title')).toBeHidden()
    await show(page, 'all')
    await expect(part(page, 'smart-all')).toBeHidden()
    await add(page, title)
    await expect(newTodo(page)).toBeInViewport()
    await part(page, 'back').click()
    await expect(part(page, 'smart-all')).toBeVisible()
    await expect(part(page, 'title')).toBeHidden()
  })

  test('TD9: a todo says who added it and who completed it: a person, then an agent', async ({ page }) => {
    const title = unique('Who added it')
    await openTodos(page)
    await show(page, 'all')
    await add(page, title)
    // the person who typed it added it: its details say so
    await within(page, title, 'details').click()
    await expect(within(page, title, 'added-by')).toContainText('Added by')
    // (the name is the row's own text; the avatar's initials are in its shadow tree, which toHaveText reads too)
    const me = (await within(page, title, 'added-by').textContent())!.replace('Added by', '').trim()
    type Who = { id: string; name?: string; kind?: string; state: string }
    type Listed = { id: number; title: string; added_by?: Who; completed_by?: Who }
    const open = JSON.parse(await callTool(`${ID}__list_todos`, {})) as { todos: Listed[] }
    const listed = open.todos.find((t) => t.title === title)!
    expect(listed).toMatchObject({ added_by: { name: me, kind: 'user', state: 'active' } })
    expect(listed.completed_by).toBeUndefined()
    // an agent ticks it off: it completed it, and the person still added it
    await callTool(`${ID}__complete_todo`, { id: listed.id })
    await expect(row(page, title)).toHaveCount(0)
    await show(page, 'completed')
    await expect(within(page, title, 'completed-by')).toContainText(', an agent')
    const done = JSON.parse(await callTool(`${ID}__list_todos`, { completed: true })) as { todos: Listed[] }
    expect(done.todos.find((t) => t.title === title)).toMatchObject({ added_by: { name: me }, completed_by: { kind: 'agent', state: 'active' } })
    // brought back, it is completed by nobody; ticked off by the person, by them
    await check(page, title).click()
    await show(page, 'all')
    await check(page, title).click()
    await show(page, 'completed')
    await expect(within(page, title, 'completed-by')).toContainText('Completed by')
    await expect(within(page, title, 'completed-by')).toContainText(me)
    await expect(within(page, title, 'completed-by')).not.toContainText('an agent')
  })
})
