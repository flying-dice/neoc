/**
 * Skills key user journeys, end to end: the real shell, the real host, the app's own client in a frame of its window,
 * and its Luau backend, which keeps the skills in its database. Another app reads them over the bus with the public
 * `list_skills` and `get_skill`; here they are called as an agent calls them, through the host's MCP endpoint (each
 * public request is a tool), and answer the same.
 *
 * The page is built with Framework7: the window opens wide (980 by 640), so the Library, the skills and the open skill
 * are side by side. A skill is added in a sheet with its name, its SKILL.md is written in the full-window editor, and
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
const part = (page: Page, name: string): Locator => frame(page).getByTestId(`${ID}-${name}`)
// a skill’s row in the list, by its name
const rowOf = (page: Page, name: string): Locator => frame(page).getByTestId(/^skills-skill-/).filter({ hasText: name })
// the open skill's (or file's) title, in the bar of the third column
const detailTitle = (page: Page): Locator => frame(page).locator('.skills-col-detail .navbar .title')
const sheetField = (page: Page, field: 'name' | 'description' | 'path'): Locator => frame(page).locator(`#skills-sheet-${field}`)
const editorText = (page: Page): Locator => frame(page).locator('#skills-editor-text')
const editor = (page: Page): Locator => frame(page).locator('.skills-editor')

const RUN = `${Date.now()}`
const NAME = `release-notes-${RUN}`
const RENAMED = `changelog-${RUN}`
const TEXT = `---\nname: ${NAME}\ndescription: Write release notes from the merged pull requests.\n---\n\n# Release notes\n\nRun scripts/log.sh first.\n`
const FILE = { path: 'scripts/log.sh', text: '#!/bin/sh\ngit log --merges --oneline\n' }

test.describe.configure({ mode: 'serial' })

/** Write the open file in the editor and save it. */
async function write(page: Page, text: string): Promise<void> {
  await expect(editor(page)).toHaveClass(/modal-in/)
  await editorText(page).fill(text)
  await part(page, 'editor-save').click()
  await expect(editor(page)).not.toHaveClass(/modal-in/)
}

/** Add a file to the open skill: its path in the sheet, then its text in the editor it opens in. */
async function addFile(page: Page, file: { path: string; text: string }): Promise<void> {
  await part(page, 'add-file').click()
  await sheetField(page, 'path').fill(file.path)
  await part(page, 'sheet-confirm').click()
  await write(page, file.text)
  // the file is shown once saved; back to its skill
  await expect(detailTitle(page)).toHaveText(file.path)
  await part(page, 'detail-back').click()
  await expect(part(page, `file-${file.path}`)).toBeVisible()
}

/** Add a skill from the list, write its SKILL.md and add its files; it is open and listed. */
async function add(page: Page, name: string, text: string, files: { path: string; text: string }[] = []): Promise<void> {
  await part(page, 'add').click()
  await sheetField(page, 'name').fill(name)
  await part(page, 'sheet-confirm').click()
  await expect(detailTitle(page)).toHaveText(name)
  await expect(rowOf(page, name)).toBeVisible()
  await part(page, 'edit').click()
  await write(page, text)
  for (const file of files) await addFile(page, file)
}

/** Delete a skill from its More menu, answering the alert. */
async function remove(page: Page, name: string): Promise<void> {
  await rowOf(page, name).click()
  await expect(detailTitle(page)).toHaveText(name)
  await part(page, 'more').click()
  await part(page, 'menu-delete').click()
  await expect(part(page, 'confirm')).toContainText(`Delete “${name}”?`)
  await part(page, 'confirm-delete').click()
  await expect(rowOf(page, name)).toHaveCount(0)
}

test.describe('Skills journeys', () => {
  test('SK1: open Skills from the Home Screen, add a skill with a file, and see it listed by what it is for', async ({ page }) => {
    await openDesktop(page)
    await openFromHome(page, ID)
    await expect(part(page, 'library')).toBeVisible()

    await part(page, 'add').click()
    // nothing to add until it has a name, and a name that cannot be a folder's says why, with an example
    await expect(part(page, 'sheet-confirm')).toHaveAttribute('aria-disabled', 'true')
    await sheetField(page, 'name').fill('release notes')
    await expect(part(page, 'sheet-footer')).toContainText('like release-notes')
    await expect(part(page, 'sheet-confirm')).toHaveAttribute('aria-disabled', 'true')
    await sheetField(page, 'name').fill(NAME)
    await sheetField(page, 'description').fill('Write release notes from the merged pull requests.')
    await part(page, 'sheet-confirm').click()

    // the skill is open, and listed by the description of its front matter
    await expect(detailTitle(page)).toHaveText(NAME)
    await expect(rowOf(page, NAME)).toContainText('Write release notes from the merged pull requests.')
    await expect(part(page, 'properties')).toContainText('Write release notes from the merged pull requests.')

    // its SKILL.md is written in the editor, and a file whose path leaves the skill’s folder is refused beside the field
    await part(page, 'edit').click()
    await write(page, TEXT)
    await part(page, 'add-file').click()
    await sheetField(page, 'path').fill('../outside.sh')
    await expect(part(page, 'sheet-footer')).toHaveText('A path cannot have empty parts, “.” or “..”.')
    await sheetField(page, 'path').fill(FILE.path)
    await part(page, 'sheet-confirm').click()
    await write(page, FILE.text)
    await expect(detailTitle(page)).toHaveText(FILE.path)
    await part(page, 'detail-back').click()
    await expect(part(page, `file-${FILE.path}`)).toContainText('3 lines')

    // it is kept by the host, not by the page: a window opened again shows it, with its file
    await openDesktop(page, { open: [ID] })
    await rowOf(page, NAME).click()
    await part(page, 'tab-source').click()
    await expect(part(page, 'source')).toContainText('Run scripts/log.sh first.')
    await part(page, `file-${FILE.path}`).click()
    await expect(detailTitle(page)).toHaveText(FILE.path)
    await expect(part(page, 'source')).toContainText('git log --merges --oneline')
  })

  test('SK2: rename the skill, delete its file, keep or discard an edit, and delete it', async ({ page }) => {
    await openDesktop(page, { open: [ID] })
    await add(page, `other-${RUN}`, '# Other')

    // another skill’s name is refused
    await rowOf(page, NAME).click()
    await part(page, 'more').click()
    await part(page, 'menu-rename').click()
    await sheetField(page, 'name').fill(`other-${RUN}`)
    await expect(part(page, 'sheet-footer')).toHaveText(`There is a skill named “other-${RUN}” already.`)
    await sheetField(page, 'name').fill(RENAMED)
    await part(page, 'sheet-confirm').click()
    await expect(detailTitle(page)).toHaveText(RENAMED)
    await expect(rowOf(page, NAME)).toHaveCount(0)

    // its file is deleted after an alert naming it
    await part(page, `file-${FILE.path}`).click()
    await part(page, 'more').click()
    await part(page, 'menu-delete').click()
    await expect(part(page, 'confirm')).toContainText(`Delete “${FILE.path}”?`)
    await part(page, 'confirm-delete').click()
    await expect(detailTitle(page)).toHaveText(RENAMED)
    await expect(part(page, `file-${FILE.path}`)).toHaveCount(0)
    await expect(rowOf(page, RENAMED)).toContainText('No files')

    // Cancel with changes asks first; Escape keeps editing, Discard Changes leaves the file as it was saved
    await part(page, 'edit').click()
    await editorText(page).fill('# Typed')
    await part(page, 'editor-cancel').click()
    await expect(part(page, 'discard')).toHaveClass(/modal-in/)
    await page.keyboard.press('Escape')
    await expect(part(page, 'discard')).not.toHaveClass(/modal-in/)
    await expect(editorText(page)).toHaveValue('# Typed')
    await part(page, 'editor-cancel').click()
    await part(page, 'discard-discard').click()
    await expect(editor(page)).not.toHaveClass(/modal-in/)
    await part(page, 'tab-source').click()
    await expect(part(page, 'source')).toContainText('Run scripts/log.sh first.')

    // deleting asks first; Cancel keeps it
    await part(page, 'more').click()
    await part(page, 'menu-delete').click()
    await expect(part(page, 'confirm')).toContainText(`Delete “${RENAMED}”?`)
    await part(page, 'confirm-cancel').click()
    await expect(part(page, 'confirm')).toHaveCount(0)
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
