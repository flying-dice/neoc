/**
 * Projects key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window,
 * and its Luau backend, which keeps the projects, their issues and their pages in the app's database and offers them to
 * agents as tools.
 *
 * The projects live on the shared host, so each test makes its own (a name and a key no other run has) and finds what
 * it made by name.
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { chooseLayout, expect, expectNoOverflow, frameOf, openDesktop, openFromHome, resizeWindow, test, windowOf } from '../../../e2e/fixtures'
import { callTool } from '../../../e2e/host/pair'

const ID = 'projects'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
// the kit's text field holds the real input in its shadow tree
const field = (page: Page, name: string): Locator => part(page, name).locator('input')
// and the kit's picker its select
const picker = (page: Page, name: string): Locator => part(page, name).locator('select')

let serial = 0
const unique = (what: string): string => `${what} ${Date.now().toString(36)}-${++serial}`
/** A key no other run has, whichever worker makes it: a letter, then four digits of base 36 drawn at random. */
const uniqueKey = (): string => `K${Math.floor(Math.random() * 36 ** 4).toString(36).toUpperCase().padStart(4, '0')}`

// Everything is found by its test id. A project and an issue are named after their keys (`projects-project-WEB`,
// `projects-card-WEB-1`), which a journey knows: it chose the project's key, and issues are numbered from 1. A page has
// no such name (its id is the backend's), so its row is the one of that kind with the title the journey gave it.
type Status = 'todo' | 'doing' | 'done'
/** A project in the sidebar, by its key. */
const projectRow = (page: Page, key: string): Locator => part(page, `project-${key}`)
/** An issue's row on the board, by the issue's key (`WEB-1`); `name` is a part of it (its button that moves it on). */
const card = (page: Page, issue: string, name?: string): Locator => part(page, name ? `card-${issue}-${name}` : `card-${issue}`)
const column = (page: Page, status: Status): Locator => part(page, `column-${status}`)
/** An issue's row where it is in a column of the board. */
const cardIn = (page: Page, status: Status, issue: string): Locator => column(page, status).getByTestId(`${ID}-card-${issue}`)
/** An issue's row in the list of issues, by the issue's key. */
const issueRow = (page: Page, issue: string): Locator => part(page, `issue-row-${issue}`)
/** A page in the list of pages, by its title. */
const pageRow = (page: Page, title: string): Locator => frame(page).getByTestId(/^projects-page-row-\d+$/).filter({ hasText: title })
/** A page in the list under the open page, by its title. */
const subpageRow = (page: Page, title: string): Locator => frame(page).getByTestId(/^projects-subpage-\d+$/).filter({ hasText: title })

async function openProjects(page: Page): Promise<void> {
  await openDesktop(page, { open: [ID] })
  await expect(part(page, 'app')).toBeVisible()
  await expect(part(page, 'new')).toBeVisible()
}

/** A project of its own for a journey, shown as soon as it is added. */
async function addProject(page: Page, name: string, key: string): Promise<void> {
  await part(page, 'new').click()
  await field(page, 'form-name').fill(name)
  await field(page, 'form-key').fill(key)
  await part(page, 'form-add').click()
  await expect(part(page, 'title')).toHaveText(name)
  await expect(part(page, 'key')).toHaveText(key)
}

/** Raise an issue; `issue` is the key it is expected to take (`WEB-1`). It starts in the first column. */
async function addIssue(page: Page, title: string, issue: string): Promise<void> {
  await field(page, 'new-issue-input').fill(title)
  await field(page, 'new-issue-input').press('Enter')
  await expect(cardIn(page, 'todo', issue)).toHaveJSProperty('heading', title)
}

test.describe('Projects journeys', () => {
  test('PJ1: open Projects from the Dock, and start a project', async ({ page }) => {
    const name = unique('Website')
    const key = uniqueKey()
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(windowOf(page, ID)).toBeVisible()
    await part(page, 'new').click()
    // nothing to add yet: the button cannot be pressed, and that is not an error
    await expect(part(page, 'form-add')).toHaveJSProperty('disabled', true)
    await field(page, 'form-name').fill(name)
    // the key follows the name until one is typed
    await expect(field(page, 'form-key')).not.toHaveValue('')
    await field(page, 'form-key').fill(key)
    await part(page, 'form-add').click()
    await expect(part(page, 'title')).toHaveText(name)
    await expect(projectRow(page, key)).toHaveAttribute('selected', '')
    for (const status of ['todo', 'doing', 'done'] as const) await expect(column(page, status)).toBeVisible()
  })

  test('PJ2: a key another project has is said at the form, and a key that is not one before it is sent', async ({ page }) => {
    const key = uniqueKey()
    await openProjects(page)
    await addProject(page, unique('First'), key)
    await part(page, 'new').click()
    await field(page, 'form-name').fill(unique('Second'))
    await field(page, 'form-key').fill('1')
    await field(page, 'form-key').press('Tab')
    await expect(part(page, 'form')).toHaveJSProperty('footerTone', 'error')
    await expect(part(page, 'form')).toHaveJSProperty('footer', 'A key is two to five letters or digits, a letter first, like WEB.')
    await expect(part(page, 'form-add')).toHaveJSProperty('disabled', true)
    await field(page, 'form-key').fill(key)
    await expect(part(page, 'form')).toHaveJSProperty('footerTone', 'note')
    await part(page, 'form-add').click()
    await expect(part(page, 'form')).toHaveJSProperty('footer', `Another project has the key ${key}.`)
    await expect(part(page, 'failure')).toHaveCount(0)
    // something is typed: Cancel asks first, and Keep Editing leaves the form as it was
    await part(page, 'form-cancel').click()
    await part(page, 'form-discard-keep').click()
    await expect(field(page, 'form-name')).not.toHaveValue('')
    // Escape is Cancel
    await field(page, 'form-name').press('Escape')
    await part(page, 'form-discard-discard').click()
    await expect(part(page, 'form')).toHaveCount(0)
    // nothing typed: Cancel leaves at once
    await part(page, 'new').click()
    await part(page, 'form-cancel').click()
    await expect(part(page, 'form')).toHaveCount(0)
  })

  test('PJ3: raise an issue, move it across the board, and change it', async ({ page }) => {
    const key = uniqueKey()
    const title = unique('Fix the footer')
    await openProjects(page)
    await addProject(page, unique('Board'), key)
    const issue = `${key}-1`
    await addIssue(page, title, issue)
    await expect(field(page, 'new-issue-input')).toHaveValue('') // ready for the next
    await expect(card(page, issue)).toHaveJSProperty('subheading', `${issue} · Task`)
    // the button on the card moves it one column on
    await card(page, issue, 'advance').click()
    await expect(cardIn(page, 'doing', issue)).toBeVisible()
    await expect(part(page, 'column-todo-count')).toHaveText('0')
    // open it: its column, its kind and its priority are choices; its title is typed over
    await card(page, issue).click()
    await expect(part(page, 'issue-key')).toHaveText(issue)
    await part(page, 'issue-status').locator('select').selectOption('done')
    await part(page, 'issue-type').locator('select').selectOption('bug')
    await part(page, 'issue-priority').locator('select').selectOption('high')
    await field(page, 'issue-title').fill(`${title}, for good`)
    await field(page, 'issue-title').press('Enter')
    await part(page, 'issue-description').locator('textarea').fill('The links go nowhere.')
    await part(page, 'issue-description').locator('textarea').press('Tab')
    await part(page, 'issue-back').click()
    await expect(cardIn(page, 'done', issue)).toBeVisible()
    await expect(card(page, issue)).toHaveJSProperty('heading', `${title}, for good`)
    await expect(card(page, issue)).toHaveJSProperty('subheading', `${issue} · Bug · High`)
    // the list of issues says the same
    await part(page, 'tab-issues').click()
    const row = issueRow(page, issue)
    await expect(row).toHaveJSProperty('heading', `${title}, for good`)
    await expect(row).toHaveJSProperty('subheading', `${key}-1 · Bug · High`)
    await expect(row).toHaveJSProperty('value', 'Done')
    await row.click()
    await expect(part(page, 'issue-description').locator('textarea')).toHaveValue('The links go nowhere.')
    // deleting asks first
    await part(page, 'issue-remove').click()
    await part(page, 'issue-confirm-confirm').click()
    await expect(part(page, 'issues-empty')).toBeVisible()
  })

  test('PJ4: drag a card to another column', async ({ page }) => {
    const title = unique('Drag me')
    await openProjects(page)
    const key = uniqueKey()
    await addProject(page, unique('Dragging'), key)
    await addIssue(page, title, `${key}-1`)
    await card(page, `${key}-1`).dragTo(column(page, 'done'))
    await expect(cardIn(page, 'done', `${key}-1`)).toBeVisible()
    await expect(part(page, 'column-done-count')).toHaveText('1')
  })

  test('PJ5: write a page, a page under it, and delete both', async ({ page }) => {
    const title = unique('Design')
    const under = unique('Colours')
    await openProjects(page)
    await addProject(page, unique('Writing'), uniqueKey())
    await part(page, 'tab-pages').click()
    await expect(part(page, 'pages-empty')).toBeVisible()
    await field(page, 'new-page-input').fill(title)
    await field(page, 'new-page-input').press('Enter')
    // a new page opens ready to be written
    await part(page, 'page-text').locator('textarea').fill('How it should look.\n\nCalm and plain.')
    await part(page, 'page-done').click()
    await expect(part(page, 'page-title')).toHaveText(title)
    await expect(part(page, 'page-body')).toHaveText('How it should look.\n\nCalm and plain.')
    // Cancel with nothing changed leaves at once
    await part(page, 'page-edit').click()
    await part(page, 'page-cancel').click()
    await expect(part(page, 'page-body')).toContainText('Calm and plain.')
    // Cancel with something typed asks first; Discard Changes drops it
    await part(page, 'page-edit').click()
    await part(page, 'page-text').locator('textarea').fill('Thrown away.')
    await part(page, 'page-cancel').click()
    await part(page, 'page-discard-discard').click()
    await expect(part(page, 'page-body')).toContainText('Calm and plain.')
    // a page named here goes under it
    await field(page, 'new-subpage-input').fill(under)
    await field(page, 'new-subpage-input').press('Enter')
    await part(page, 'page-done').click()
    await expect(part(page, 'page-path')).toHaveText(title)
    await part(page, 'page-back').click()
    await expect(part(page, 'page-title')).toHaveText(title)
    await expect(subpageRow(page, under)).toBeVisible()
    await part(page, 'page-back').click()
    await expect(pageRow(page, under)).toHaveJSProperty('subheading', `In ${title}`)
    // deleting the page takes the page under it
    await pageRow(page, title).first().click()
    await part(page, 'page-remove').click()
    await expect(part(page, 'page-confirm')).toContainText('The pages under it are deleted with it.')
    await part(page, 'page-confirm-confirm').click()
    await expect(part(page, 'pages-empty')).toBeVisible()
  })

  test('PJ6: an agent raises an issue, moves it and writes a page; the open window follows', async ({ page }) => {
    const key = uniqueKey()
    const title = unique('From the agent')
    const written = unique('Notes')
    await openProjects(page)
    await addProject(page, unique('Agents'), key)
    // the agent calls the app's tools over MCP; a tool tells the open window with a notification: no reload, no click
    const added = JSON.parse(await callTool(`${ID}__add_issue`, { project: key, title, type: 'bug', priority: 'high' })) as { key: string }
    expect(added.key).toBe(`${key}-1`)
    await expect(cardIn(page, 'todo', added.key)).toBeVisible()
    await expect(card(page, added.key)).toHaveJSProperty('heading', title)
    expect(await callTool(`${ID}__list_issues`, { project: key })).toContain(title)
    await callTool(`${ID}__move_issue`, { key: added.key, status: 'done' })
    await expect(cardIn(page, 'done', added.key)).toBeVisible()
    await callTool(`${ID}__write_page`, { project: key, title: written, body: 'Said the agent.' })
    await part(page, 'tab-pages').click()
    await pageRow(page, written).click()
    await expect(part(page, 'page-body')).toHaveText('Said the agent.')
    // the page is rewritten while it is open: its text follows
    await callTool(`${ID}__write_page`, { project: key, title: written, body: 'Said the agent, again.' })
    await expect(part(page, 'page-body')).toHaveText('Said the agent, again.')
    expect(await callTool(`${ID}__read_page`, { project: key, title: written })).toContain('Said the agent, again.')
    expect(await callTool(`${ID}__list_pages`, { project: key })).toContain(written)
  })

  test('PJ7: close the window and come back: the project is still there, and can be deleted', async ({ page }) => {
    const name = unique('Remember me')
    const title = unique('Still here')
    await openProjects(page)
    const key = uniqueKey()
    await addProject(page, name, key)
    await addIssue(page, title, `${key}-1`)
    await chooseLayout(page, ID, 'close')
    await expect(windowOf(page, ID)).toHaveCount(0)
    await openFromHome(page, ID)
    await projectRow(page, key).click()
    await expect(card(page, `${key}-1`)).toHaveJSProperty('heading', title)
    await part(page, 'delete').click()
    await expect(part(page, 'confirm')).toContainText('Its issues and its pages are deleted with it.')
    await part(page, 'confirm-confirm').click()
    await expect(projectRow(page, key)).toHaveCount(0)
  })

  test('PJ8: the Projects window at its smallest still works', async ({ page }) => {
    const name = unique('Small')
    const title = unique('In a small window')
    await openProjects(page)
    const key = uniqueKey()
    await addProject(page, name, key)
    await resizeWindow(page, ID, 100, 100)
    const win = (await windowOf(page, ID).boundingBox())!
    expect(Math.round(win.width), 'the minimum width of the contract').toBe(420)
    expect(Math.round(win.height), 'the minimum height of the contract').toBe(480)
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    // under 700 wide (the kit's split view) the projects and the one that is shown are one column each
    await expect(part(page, 'title')).toBeVisible()
    await expect(part(page, 'new')).toBeHidden()
    await addIssue(page, title, `${key}-1`)
    await expectNoOverflow(page.getByTestId(`window-${ID}-content`))
    await part(page, 'back').click()
    await expect(projectRow(page, key)).toBeVisible()
    await expect(part(page, 'title')).toBeHidden()
  })

  test('PJ9: assign an issue; the card says who reported it, who it is for and who changed it last', async ({ page }) => {
    const key = uniqueKey()
    await openProjects(page)
    await addProject(page, unique('People'), key)
    const issue = `${key}-1`
    await addIssue(page, unique('Who is on it'), issue)
    // the person who added it reported it, and changed it last; nobody is assigned yet
    await expect(card(page, issue, 'reporter')).toContainText('Reported by')
    // (the name is the card's own text; the avatar's initials are in its shadow tree, which toHaveText reads too)
    const me = (await card(page, issue, 'reporter').textContent())!.replace('Reported by', '').trim()
    await expect(card(page, issue, 'changed-by')).toContainText(me)
    await expect(card(page, issue, 'assignee')).toHaveCount(0)
    // assigned in the issue, from the people and the agents of the host
    await card(page, issue, 'open').click()
    await expect(part(page, 'issue-reporter')).toHaveJSProperty('heading', me)
    await picker(page, 'issue-assignee').selectOption({ label: me })
    await expect(part(page, 'issue-assignee')).not.toHaveJSProperty('value', '')
    await part(page, 'issue-back').click()
    await expect(card(page, issue, 'assignee')).toContainText('Assigned to')
    await expect(card(page, issue, 'assignee')).toContainText(me)
    // and unassigned again
    await card(page, issue, 'open').click()
    await picker(page, 'issue-assignee').selectOption('')
    await expect(part(page, 'issue-assignee')).toHaveJSProperty('value', '')
    await part(page, 'issue-back').click()
    await expect(card(page, issue, 'assignee')).toHaveCount(0)
  })

  test('PJ10: an agent finds who can be assigned, takes an issue and gives it back; the open window follows', async ({ page }) => {
    const key = uniqueKey()
    const title = unique('For an agent')
    await openProjects(page)
    await addProject(page, unique('Assigning'), key)
    type Member = { id: string; name: string; kind: 'user' | 'agent' }
    const listed = JSON.parse(await callTool(`${ID}__list_members`, {})) as { you?: string; members: Member[] }
    const you = listed.members.find((m) => m.id === listed.you)
    expect(you?.kind).toBe('agent')
    const agent = you!
    // it raises an issue for itself: it reported it, and it is on it
    const added = JSON.parse(await callTool(`${ID}__add_issue`, { project: key, title, assignee: agent.id })) as { key: string }
    await expect(card(page, added.key, 'reporter')).toContainText(agent.name)
    await expect(card(page, added.key, 'assignee')).toContainText(`${agent.name}, an agent`)
    const issues = JSON.parse(await callTool(`${ID}__list_issues`, { project: key })) as { issues: Record<string, unknown>[] }
    expect(issues.issues[0]).toMatchObject({
      key: added.key,
      reporter: { id: agent.id, name: agent.name, kind: 'agent', state: 'active' },
      assignee: { id: agent.id, name: agent.name, kind: 'agent', state: 'active' },
      updated_by: { id: agent.id }
    })
    // it gives the issue back
    await callTool(`${ID}__assign_issue`, { key: added.key })
    await expect(card(page, added.key, 'assignee')).toHaveCount(0)
    // an id that names nobody is refused, in words
    await expect(callTool(`${ID}__assign_issue`, { key: added.key, assignee: 'nobody' })).rejects.toThrow('There is no member with the id nobody.')
  })
})
