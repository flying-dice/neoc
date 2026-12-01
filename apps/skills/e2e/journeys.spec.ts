/**
 * Skills key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window,
 * and its Luau backend, which keeps the skills in its database. Another app reads them over the bus with the public
 * `list_skills` and `get_skill`; here they are called as an agent calls them, through the host's MCP endpoint (each
 * public request is a tool), and answer the same.
 *
 * The page is built with uikit-lit (UIKit's views in the browser) and driven as XCUITest drives a UIKit app, by roles
 * and names: the window opens wide (980 by 640), so the Library, the skills and the open skill are side by side. A skill is added in a sheet with its name, its SKILL.md is written in the full-window editor, and
 * each file is added and saved on its own.
 *
 * The journeys are one person's story, one after another on the shared host: add a skill with a file, change it and
 * remove it, and have another app read them. Each skill’s name ends in this run's own mark, so what another run or
 * another app's journeys left behind is not in the way.
 */
import type { FrameLocator, Locator, Page } from '@playwright/test'
import { expect, frameOf, openDesktop, openFromHome, test } from '../../../e2e/fixtures'
import { callTool } from '../../../e2e/host/pair'

const ID = 'skills'
const frame = (page: Page): FrameLocator => frameOf(page, ID)
const visible = (l: Locator): Locator => l.locator('visible=true').first()
/** A visible button (bar item, alert or menu action) by its name. */
const button = (page: Page, name: string | RegExp): Locator => visible(frame(page).getByRole('button', { name, exact: typeof name === 'string' }))
// a skill’s row in the list, by its name
const rowOf = (page: Page, name: string): Locator => frame(page).getByRole('list', { name: 'Skills' }).getByRole('listitem', { name: new RegExp(`^${name}(,|$)`) })
// a row of the open skill (a file, Add File…, a property), by its leading text
const rowStarting = (page: Page, text: string): Locator => visible(frame(page).getByRole('listitem').filter({ hasText: new RegExp(`^\\s*${text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`) }))
// the bar of the open skill (or file) shows its title
const titled = (page: Page, title: string): Locator => visible(frame(page).getByRole('navigation').filter({ hasText: new RegExp(`^\\s*${title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}`) }))
const sheetField = (page: Page, field: 'Name' | 'Description' | 'Path'): Locator => visible(frame(page).getByRole('textbox', { name: field, exact: true }))
const editorText = (page: Page): Locator => visible(frame(page).getByRole('textbox', { name: /^Text of / }))
const confirm = (page: Page): Locator => button(page, /^(Add|Save)$/)
const back = (page: Page): Promise<void> => visible(frame(page).getByRole('navigation').getByRole('button')).click()

const RUN = `${Date.now()}`
const NAME = `release-notes-${RUN}`
const RENAMED = `changelog-${RUN}`
const TEXT = `---\nname: ${NAME}\ndescription: Write release notes from the merged pull requests.\n---\n\n# Release notes\n\nRun scripts/log.sh first.\n`
const FILE = { path: 'scripts/log.sh', text: '#!/bin/sh\ngit log --merges --oneline\n' }

test.describe.configure({ mode: 'serial' })

/** Write the open file in the editor and save it. */
async function write(page: Page, text: string): Promise<void> {
  await expect(editorText(page)).toBeVisible()
  await editorText(page).fill(text)
  await button(page, 'Save').click()
  await expect(frame(page).getByRole('textbox', { name: /^Text of / })).toHaveCount(0)
}

/** Add a file to the open skill: its path in the sheet, then its text in the editor it opens in. */
async function addFile(page: Page, file: { path: string; text: string }): Promise<void> {
  await rowStarting(page, 'Add File…').click()
  await sheetField(page, 'Path').fill(file.path)
  await confirm(page).click()
  await write(page, file.text)
  // the file is shown once saved; back to its skill
  await expect(titled(page, file.path)).toBeVisible()
  await back(page)
  await expect(rowStarting(page, file.path)).toBeVisible()
}

/** Add a skill from the list, write its SKILL.md and add its files; it is open and listed. */
async function add(page: Page, name: string, text: string, files: { path: string; text: string }[] = []): Promise<void> {
  await button(page, 'Add Skill').click()
  await sheetField(page, 'Name').fill(name)
  await confirm(page).click()
  await expect(titled(page, name)).toBeVisible()
  await expect(rowOf(page, name)).toBeVisible()
  await button(page, 'Edit').click()
  await write(page, text)
  for (const file of files) await addFile(page, file)
}

/** Delete a skill from its More menu, answering the alert. */
async function remove(page: Page, name: string): Promise<void> {
  await rowOf(page, name).click()
  await expect(titled(page, name)).toBeVisible()
  await button(page, /^More for (skill|file)$/).click()
  await visible(frame(page).getByRole('menu').getByRole('button', { name: /^Delete (Skill|File)$/ })).click()
  await expect(frame(page).getByText(`Delete “${name}”?`)).toBeVisible()
  await button(page, 'Delete').click()
  await expect(rowOf(page, name)).toHaveCount(0)
}

test.describe('Skills journeys', () => {
  test('SK1: open Skills from the Home Screen, add a skill with a file, and see it listed by what it is for', async ({ page }) => {
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(frame(page).getByRole('list', { name: 'Library' })).toBeVisible()

    await button(page, 'Add Skill').click()
    // nothing to add until it has a name, and a name that cannot be a folder's says why, with an example
    await expect(confirm(page)).toHaveAttribute('aria-disabled', 'true')
    await sheetField(page, 'Name').fill('release notes')
    await expect(frame(page).getByText('like release-notes')).toBeVisible()
    await expect(confirm(page)).toHaveAttribute('aria-disabled', 'true')
    await sheetField(page, 'Name').fill(NAME)
    await sheetField(page, 'Description').fill('Write release notes from the merged pull requests.')
    await confirm(page).click()

    // the skill is open, and listed by the description of its front matter
    await expect(titled(page, NAME)).toBeVisible()
    await expect(rowOf(page, NAME)).toContainText('Write release notes from the merged pull requests.')
    await expect(rowStarting(page, 'Description')).toContainText('Write release notes from the merged pull requests.')

    // its SKILL.md is written in the editor, and a file whose path leaves the skill’s folder is refused beside the field
    await button(page, 'Edit').click()
    await write(page, TEXT)
    await rowStarting(page, 'Add File…').click()
    await sheetField(page, 'Path').fill('../outside.sh')
    await expect(frame(page).getByText('A path cannot have empty parts, “.” or “..”.')).toBeVisible()
    await sheetField(page, 'Path').fill(FILE.path)
    await confirm(page).click()
    await write(page, FILE.text)
    await expect(titled(page, FILE.path)).toBeVisible()
    await back(page)
    await expect(rowStarting(page, FILE.path)).toContainText('3 lines')

    // it is kept by the host, not by the page: a window opened again shows it, with its file
    await openDesktop(page, { open: [ID] })
    await rowOf(page, NAME).click()
    await visible(frame(page).getByRole('tab', { name: 'Source' })).click()
    await expect(visible(frame(page).getByText('Run scripts/log.sh first.'))).toBeVisible()
    await rowStarting(page, FILE.path).click()
    await expect(titled(page, FILE.path)).toBeVisible()
    await expect(visible(frame(page).getByText('git log --merges --oneline'))).toBeVisible()
  })

  test('SK2: rename the skill, delete its file, keep or discard an edit, and delete it', async ({ page }) => {
    await openDesktop(page, { open: [ID] })
    await add(page, `other-${RUN}`, '# Other')

    // another skill’s name is refused
    await rowOf(page, NAME).click()
    await button(page, /^More for (skill|file)$/).click()
    await visible(frame(page).getByRole('menu').getByRole('button', { name: /^Rename (Skill|File)…$/ })).click()
    await sheetField(page, 'Name').fill(`other-${RUN}`)
    await expect(frame(page).getByText(`There is a skill named “other-${RUN}” already.`)).toBeVisible()
    await sheetField(page, 'Name').fill(RENAMED)
    await confirm(page).click()
    await expect(titled(page, RENAMED)).toBeVisible()
    await expect(rowOf(page, NAME)).toHaveCount(0)

    // its file is deleted after an alert naming it
    await rowStarting(page, FILE.path).click()
    await button(page, /^More for (skill|file)$/).click()
    await visible(frame(page).getByRole('menu').getByRole('button', { name: /^Delete (Skill|File)$/ })).click()
    await expect(frame(page).getByText(`Delete “${FILE.path}”?`)).toBeVisible()
    await button(page, 'Delete').click()
    await expect(titled(page, RENAMED)).toBeVisible()
    await expect(rowStarting(page, FILE.path)).toHaveCount(0)
    await expect(rowOf(page, RENAMED)).toContainText('No files')

    // Cancel with changes asks first; a tap outside keeps editing, Discard Changes leaves the file as it was saved
    await button(page, 'Edit').click()
    await editorText(page).fill('# Typed')
    await button(page, 'Cancel').click()
    await expect(frame(page).getByText('You have unsaved changes to SKILL.md.')).toBeVisible()
    // a tap outside the popover keeps editing, as in UIKit
    await frame(page).locator('ui-window').click({ position: { x: 900, y: 600 } })
    await expect(frame(page).getByText('You have unsaved changes to SKILL.md.')).toHaveCount(0)
    await expect(editorText(page)).toHaveValue('# Typed')
    await button(page, 'Cancel').click()
    await button(page, 'Discard Changes').click()
    await expect(frame(page).getByRole('textbox', { name: /^Text of / })).toHaveCount(0)
    await visible(frame(page).getByRole('tab', { name: 'Source' })).click()
    await expect(visible(frame(page).getByText('Run scripts/log.sh first.'))).toBeVisible()

    // deleting asks first; Cancel keeps it
    await button(page, /^More for (skill|file)$/).click()
    await visible(frame(page).getByRole('menu').getByRole('button', { name: /^Delete (Skill|File)$/ })).click()
    await expect(frame(page).getByText(`Delete “${RENAMED}”?`)).toBeVisible()
    await button(page, 'Cancel').click()
    await expect(frame(page).getByText(`Delete “${RENAMED}”?`)).toHaveCount(0)
    await expect(rowOf(page, RENAMED)).toBeVisible()

    await remove(page, RENAMED)
    await remove(page, `other-${RUN}`)
  })

  test('SK3: another app reads the skills: it lists them by what they are for, and reads one with its files', async ({ page }) => {
    await openDesktop(page, { open: [ID] })
    await add(page, NAME, TEXT, [FILE])
    // a quoted description, and a folded one over two lines
    const quoted = `quoted-${RUN}`
    const folded = `folded-${RUN}`
    await add(page, quoted, '---\ndescription: "Say: it is \\"done\\"."\n---\n# Quoted')
    await add(page, folded, '---\ndescription: >\n  Fold these\n  two lines.\nname: folded\n---\n# Folded')

    // the public `list_skills`, by name, each with the description of its front matter
    const listed = JSON.parse(await callTool(`${ID}__list_skills`, {})) as { skills: { name: string; description: string }[] }
    const mine = listed.skills.filter((s) => s.name.endsWith(RUN))
    expect(mine).toEqual([
      { name: folded, description: 'Fold these two lines.' },
      { name: quoted, description: 'Say: it is "done".' },
      { name: NAME, description: 'Write release notes from the merged pull requests.' }
    ])
    // and `get_skill`: its SKILL.md and its other files
    expect(JSON.parse(await callTool(`${ID}__get_skill`, { name: NAME }))).toEqual({ name: NAME, text: TEXT, files: [FILE] })
    await expect(callTool(`${ID}__get_skill`, { name: `nothing-${RUN}` })).rejects.toThrow(`There is no skill named nothing-${RUN}.`)

    for (const name of [NAME, quoted, folded]) await remove(page, name)
    expect(JSON.parse(await callTool(`${ID}__list_skills`, {})).skills.filter((s: { name: string }) => s.name.endsWith(RUN))).toEqual([])
  })
})
