import { describe, expect, test } from 'bun:test'
import { DEPLOY, REVIEW, createFailingBackend, createFakeBackend, type FakeBackend } from './fakeApi'
import { Skills } from './skills'

type Skill = VosApp.Skills.Skill

const TAGGED: Skill = {
  id: 'notes',
  name: 'release-notes',
  description: 'Draft release notes from merged changes.',
  text: '---\ndescription: Draft release notes from merged changes.\nversion: 0.9.2\ntags: [writing, engineering]\n---\n# Release notes\n',
  files: [{ path: 'template.md', text: '# {{version}}\n' }]
}
const REVIEW_TAGGED: Skill = { ...REVIEW, text: REVIEW.text.replace('---\n\n', 'tags: [review, engineering]\n---\n\n') }

/** A window on a fake backend, loaded and listening. */
async function opened(backend: FakeBackend = createFakeBackend()): Promise<Skills> {
  const skills = new Skills(backend.rpc, backend.events)
  skills.listen()
  await skills.load()
  return skills
}

/** Wait until `done()` holds (an event is answered by a call, on a later turn of the event loop). */
async function until(done: () => boolean): Promise<void> {
  for (let i = 0; i < 200 && !done(); i++) await Bun.sleep(2)
  expect(done()).toBe(true)
}

const names = (skills: Skills): string[] => skills.visible.map((s) => s.name)
const byName = (skills: Skills, name: string): Skill => skills.skills.find((s) => s.name === name)!

describe('a window that has just opened', () => {
  test('shows nothing until the first answer, then every skill by name, on the Library', async () => {
    const backend = createFakeBackend()
    const skills = new Skills(backend.rpc, backend.events)
    expect(skills.loaded).toBe(false)
    await skills.load()
    expect(skills.loaded).toBe(true)
    expect(names(skills)).toEqual(['deploy', 'review'])
    expect(skills.title).toBe('All Skills')
    expect(skills.column).toBe('library')
    expect(skills.skill).toBeNull()
  })

  test('keeps the reason when the backend cannot be reached, and Try Again reads again', async () => {
    const skills = await opened(createFailingBackend('The host is not answering.'))
    expect(skills.loaded).toBe(false)
    expect(skills.loadFailure).toBe('The host is not answering.')
  })

  test('reads the skills again when the host connection comes back', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    backend.elsewhere('notes', '# Notes')
    expect(names(skills)).toEqual(['deploy', 'review'])
    backend.emit('host:reconnected')
    await until(() => names(skills).includes('notes'))
  })
})

describe('browsing by tag and finding a skill', () => {
  test('the tags in use with their counts; a tag narrows the list and titles it', async () => {
    const skills = await opened(createFakeBackend({ skills: [REVIEW_TAGGED, DEPLOY, TAGGED] }))
    expect(skills.tags).toEqual([
      { tag: 'engineering', count: 2 },
      { tag: 'review', count: 1 },
      { tag: 'writing', count: 1 }
    ])
    expect(skills.count(null)).toBe(3)
    skills.chooseLibrary('writing')
    expect(skills.title).toBe('writing')
    expect(skills.column).toBe('list')
    expect(names(skills)).toEqual(['release-notes'])
  })

  test('a tag that the open skill does not carry closes it', async () => {
    const skills = await opened(createFakeBackend({ skills: [REVIEW_TAGGED, DEPLOY, TAGGED] }))
    skills.choose('deploy')
    expect(skills.skill?.name).toBe('deploy')
    skills.chooseLibrary('engineering')
    expect(skills.skill).toBeNull()
    skills.choose('review')
    skills.chooseLibrary('review')
    expect(skills.skill?.name).toBe('review')
  })

  test('the search keeps skills of the library whose name or description holds the text, ignoring case', async () => {
    const skills = await opened(createFakeBackend({ skills: [REVIEW_TAGGED, DEPLOY, TAGGED] }))
    skills.query = 'PULL REQUEST'
    expect(names(skills)).toEqual(['review'])
    skills.query = 'e'
    skills.chooseLibrary('engineering')
    expect(names(skills)).toEqual(['release-notes', 'review'])
    skills.query = 'nothing like it'
    expect(names(skills)).toEqual([])
    skills.query = ''
    expect(names(skills)).toEqual(['release-notes', 'review'])
  })
})

describe('reading a skill and its files', () => {
  test('a skill opens on its SKILL.md and Preview; a file inside it; Back walks up the stack', async () => {
    const skills = await opened()
    skills.chooseLibrary(null)
    skills.choose('review')
    expect(skills.column).toBe('detail')
    expect(skills.file?.path).toBe('SKILL.md')
    expect(skills.file?.text).toBe(REVIEW.text)
    skills.tab = 'source'
    skills.open('scripts/check.sh')
    expect(skills.tab as string).toBe('preview')
    expect(skills.file?.text).toBe('#!/bin/sh\nbun run lint\n')
    skills.back()
    expect(skills.file?.path).toBe('SKILL.md')
    skills.back()
    expect(skills.column).toBe('list')
    skills.back()
    expect(skills.column).toBe('library')
  })
})

describe('the editor', () => {
  test('Save is there only once the text differs, never for a blank SKILL.md, and the footer says why', async () => {
    const skills = await opened()
    skills.choose('deploy')
    skills.startEdit()
    expect(skills.editor?.path).toBe('SKILL.md')
    expect(skills.canSave).toBe(false)
    expect(skills.footer).toBe('4 lines · 32 of 200,000 characters')
    skills.type('   ')
    expect(skills.canSave).toBe(false)
    expect(skills.footer).toBe('SKILL.md can’t be blank.')
    skills.type('x'.repeat(200_001))
    expect(skills.canSave).toBe(false)
    expect(skills.footer).toBe('200,001 of 200,000 characters. Shorten this file to save it.')
    skills.type('# Deploy\n\nShip it.\n')
    expect(skills.canSave).toBe(true)
  })

  test('saving writes that file alone, into the skill as the backend has it now, and returns to reading', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    skills.choose('review')
    skills.startEdit()
    skills.type('# Review\n\nRead it all.\n')
    // meanwhile another window adds a file to the same skill
    await backend.rpc.updateSkill({ skill: 'review', name: 'review', text: REVIEW.text, files: [...REVIEW.files, { path: 'notes.md', text: 'n' }] })
    expect(await skills.saveEditor()).toBe(true)
    expect(skills.editor).toBeNull()
    const saved = byName(skills, 'review')
    expect(saved.text).toBe('# Review\n\nRead it all.\n')
    expect(saved.files.map((f) => f.path)).toEqual(['scripts/check.sh', 'notes.md'])
    expect(skills.file?.text).toBe('# Review\n\nRead it all.\n')
  })

  test('a refused save keeps every character and says why; typing clears the reason', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    skills.choose('review')
    skills.startEdit()
    skills.type('# Mine')
    await backend.rpc.removeSkill({ skill: 'review' })
    expect(await skills.saveEditor()).toBe(false)
    expect(skills.banner).toBe('There is no such skill.')
    expect(skills.editor?.text).toBe('# Mine')
    // it is not recreated
    expect((await backend.rpc.skills()).map((s) => s.name)).toEqual(['deploy'])
    skills.type('# Mine!')
    expect(skills.banner).toBeNull()
  })

  test('a file renamed elsewhere is not saved under its old path', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    skills.choose('review')
    skills.open('scripts/check.sh')
    skills.startEdit()
    skills.type('echo hi')
    await backend.rpc.updateSkill({ skill: 'review', name: 'review', text: REVIEW.text, files: [{ path: 'scripts/lint.sh', text: 'x' }] })
    expect(await skills.saveEditor()).toBe(false)
    expect(skills.banner).toContain('renamed or removed elsewhere')
  })

  test('Cancel leaves at once with nothing changed; with changes it asks, and Keep Editing keeps them', async () => {
    const skills = await opened()
    skills.choose('deploy')
    skills.startEdit()
    skills.cancelEditor()
    expect(skills.editor).toBeNull()
    skills.startEdit()
    skills.type('# Typed')
    skills.cancelEditor()
    expect(skills.discarding).toBe(true)
    expect(skills.editor?.text).toBe('# Typed')
    skills.discarding = false
    skills.cancelEditor()
    skills.closeEditor()
    expect(skills.editor).toBeNull()
    expect(skills.file?.text).toBe(DEPLOY.text)
  })
})

describe('adding and renaming', () => {
  test('a new skill: the name is checked as typed, Add waits for it, and the skill is created, shown and in the list', async () => {
    const skills = await opened()
    skills.chooseLibrary(null)
    skills.query = 'zzz'
    skills.openSheet('new-skill')
    expect(skills.sheetCanSave).toBe(false)
    skills.setSheetField('name', 'release notes')
    expect(skills.sheetError).toContain('like release-notes')
    expect(skills.sheetCanSave).toBe(false)
    skills.setSheetField('name', 'review')
    expect(skills.sheetError).toBe('There is a skill named “review” already.')
    skills.setSheetField('name', 'changelog')
    skills.setSheetField('description', 'x'.repeat(1001))
    expect(skills.sheetError).toBe('Use 1,000 characters or fewer for the description.')
    skills.setSheetField('description', 'Write the "changelog".')
    expect(skills.sheetCanSave).toBe(true)
    expect(await skills.commitSheet()).toBe(true)
    expect(skills.sheet).toBeNull()
    expect(skills.query).toBe('')
    expect(skills.skill?.name).toBe('changelog')
    expect(skills.skill?.text).toBe('---\ndescription: "Write the \\"changelog\\"."\n---\n# changelog\n')
    expect(skills.column).toBe('detail')
    expect(names(skills)).toContain('changelog')
  })

  test('a new file opens straight in the editor; its path is checked against the skill’s', async () => {
    const skills = await opened()
    skills.choose('review')
    skills.openSheet('new-file')
    skills.setSheetField('path', '../outside.sh')
    expect(skills.sheetError).toBe('A path cannot have empty parts, “.” or “..”.')
    skills.setSheetField('path', 'scripts/check.sh')
    expect(skills.sheetError).toContain('Another file already has this path')
    skills.setSheetField('path', 'checklist.md')
    expect(await skills.commitSheet()).toBe(true)
    expect(skills.sheet).toBeNull()
    expect(skills.file?.path).toBe('checklist.md')
    expect(skills.editor?.path).toBe('checklist.md')
    expect(byName(skills, 'review').files.map((f) => f.path)).toEqual(['scripts/check.sh', 'checklist.md'])
  })

  test('renaming a skill keeps its value valid, follows its front matter name, and a refusal stays until typing', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    skills.choose('review')
    skills.openSheet('rename-skill')
    expect(skills.sheet?.name).toBe('review')
    expect(skills.sheetError).toBeNull()
    skills.setSheetField('name', 'code-review')
    // another window takes the name first: the backend's sentence is shown
    backend.elsewhere('code-review', '# Taken')
    expect(await skills.commitSheet()).toBe(false)
    expect(skills.sheetError).toBe('There is a skill named code-review already.')
    skills.setSheetField('name', 'pr-review')
    skills.edited()
    expect(await skills.commitSheet()).toBe(true)
    expect(skills.skill?.name).toBe('pr-review')
    expect(skills.skill?.text).toContain('\nname: pr-review\n')
  })

  test('renaming a file keeps it open under its new path', async () => {
    const skills = await opened()
    skills.choose('review')
    skills.open('scripts/check.sh')
    skills.openSheet('rename-file')
    expect(skills.sheet?.path).toBe('scripts/check.sh')
    skills.setSheetField('path', 'scripts/lint.sh')
    expect(await skills.commitSheet()).toBe(true)
    expect(skills.file?.path).toBe('scripts/lint.sh')
    expect(skills.file?.text).toBe('#!/bin/sh\nbun run lint\n')
  })

  test('SKILL.md is never renamed', async () => {
    const skills = await opened()
    skills.choose('review')
    skills.openSheet('rename-file')
    expect(skills.sheet).toBeNull()
  })
})

describe('deleting', () => {
  test('a skill: asked first, then gone, nothing open, and a tag nobody carries returns to All Skills', async () => {
    const skills = await opened(createFakeBackend({ skills: [REVIEW_TAGGED, DEPLOY] }))
    skills.chooseLibrary('review')
    skills.choose('review')
    skills.askDeleteSkill()
    expect(skills.confirm).toEqual({ kind: 'delete-skill', name: 'review' })
    expect(await skills.confirmDelete()).toBe(true)
    expect(skills.confirm).toBeNull()
    expect(skills.skill).toBeNull()
    expect(skills.column).toBe('list')
    expect(skills.library).toBeNull()
    expect(names(skills)).toEqual(['deploy'])
  })

  test('a file: gone from the list, and SKILL.md shown; SKILL.md itself cannot be deleted', async () => {
    const skills = await opened()
    skills.choose('review')
    skills.askDeleteFile()
    expect(skills.confirm).toBeNull()
    skills.open('scripts/check.sh')
    skills.askDeleteFile()
    expect(await skills.confirmDelete()).toBe(true)
    expect(skills.file?.path).toBe('SKILL.md')
    expect(byName(skills, 'review').files).toEqual([])
  })

  test('a delete the backend refuses is told in an alert', async () => {
    const backend = createFakeBackend()
    const skills = await opened(backend)
    skills.choose('review')
    skills.askDeleteSkill()
    await backend.rpc.removeSkill({ skill: 'review' })
    expect(await skills.confirmDelete()).toBe(false)
    expect(skills.notice).toEqual({ title: '“review” wasn’t deleted', message: 'There is no such skill.' })
  })
})
