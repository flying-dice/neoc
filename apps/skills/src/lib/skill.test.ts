import { describe, expect, test } from 'bun:test'
import {
  blocksOf,
  breakable,
  checkName,
  checkPath,
  frontMatter,
  keyLabel,
  linesOf,
  middleCut,
  metaOf,
  newSkillText,
  spansOf,
  tagCounts,
  tagsOf,
  tileIndex,
  versionOf
} from './skill'

type Skill = VosApp.Skills.Skill
const skill = (name: string, text: string, files: { path: string; text: string }[] = []): Skill => ({ id: name, name, description: '', text, files })

describe('front matter', () => {
  test('reads each key, unquoting values and dropping a comment, and keeps the body after it', () => {
    const fm = frontMatter('---\nname: review # the folder\ndescription: "Say \\"done\\" # not a comment"\nversion: \'1.2.0\'\n---\n\n# Review\n')
    expect(fm.props).toEqual([
      ['name', 'review'],
      ['description', 'Say "done" # not a comment'],
      ['version', '1.2.0']
    ])
    expect(fm.body).toBe('# Review')
  })

  test('joins a folded value and keeps a block list as a line', () => {
    const fm = frontMatter('---\ndescription: >\n  Draft notes from the\n  merged changes\ntags:\n  - writing\n  - Engineering\n---\nbody')
    expect(fm.props).toEqual([
      ['description', 'Draft notes from the merged changes'],
      ['tags', 'writing, Engineering']
    ])
  })

  test('is all body when there is none, or it is never closed', () => {
    expect(frontMatter('# Triage')).toEqual({ props: [], body: '# Triage' })
    expect(frontMatter('---\nname: open\n# never closed')).toEqual({ props: [], body: '---\nname: open\n# never closed' })
  })
})

describe('tags and version', () => {
  test('tags come from a flow list, a block list or a comma-separated line, without quotes or capitals', () => {
    expect(tagsOf('---\ntags: [Engineering, "review"]\n---\n')).toEqual(['engineering', 'review'])
    expect(tagsOf("---\ntags:\n  - 'Data'\n  - ops\n---\n")).toEqual(['data', 'ops'])
    expect(tagsOf('---\ntags: writing, brand\n---\n')).toEqual(['writing', 'brand'])
    expect(tagsOf('# none')).toEqual([])
  })

  test('the version, and every tag in use with how many skills carry it, by name', () => {
    expect(versionOf('---\nversion: 1.4.0\n---\n')).toBe('1.4.0')
    expect(versionOf('# none')).toBe('')
    const skills = [skill('a', '---\ntags: [review, engineering]\n---\n'), skill('b', '---\ntags: [engineering, engineering]\n---\n'), skill('c', '# c')]
    expect(tagCounts(skills)).toEqual([
      { tag: 'engineering', count: 2 },
      { tag: 'review', count: 1 }
    ])
  })
})

describe('what rows say', () => {
  test('a skill: its tags and how many other files (SKILL.md is not counted)', () => {
    expect(metaOf(skill('a', '---\ntags: [docs]\n---\n'))).toBe('docs · No files')
    expect(metaOf(skill('a', '# a', [{ path: 'x.md', text: '' }]))).toBe('1 file')
    expect(metaOf(skill('a', '# a', [{ path: 'x', text: '' }, { path: 'y', text: '' }]))).toBe('2 files')
  })

  test('a file: how many lines', () => {
    expect(linesOf({ path: 'a', text: '' })).toBe('Empty')
    expect(linesOf({ path: 'a', text: 'one' })).toBe('1 line')
    expect(linesOf({ path: 'a', text: 'one\ntwo\n' })).toBe('3 lines')
  })

  test('a property key in title case, and a tile colour that is stable and one of nine', () => {
    expect(keyLabel('allowed-tools')).toBe('Allowed Tools')
    expect(tileIndex('code-review')).toBe(tileIndex('code-review'))
    for (const name of ['a', 'release-notes', 'api-docs', 'zz']) expect(tileIndex(name)).toBeGreaterThanOrEqual(0)
    for (const name of ['a', 'release-notes', 'api-docs', 'zz']) expect(tileIndex(name)).toBeLessThan(9)
  })
})

describe('names and paths', () => {
  test('a name: blank only gates the button; the rule with an example; another skill’s is refused', () => {
    expect(checkName('  ', [])).toBeNull()
    expect(checkName('release-notes', [])).toBeNull()
    expect(checkName('release notes', [])).toContain('like release-notes')
    expect(checkName('-x', [])).not.toBeNull()
    expect(checkName('x'.repeat(65), [])).toBe('Use 64 characters or fewer.')
    expect(checkName(' review ', ['review'])).toBe('There is a skill named “review” already.')
  })

  test('a path: relative, no empty part, . or .., not SKILL.md, not another file’s', () => {
    expect(checkPath('scripts/check.sh', [])).toBeNull()
    expect(checkPath('/etc/passwd', [])).toContain('relative path')
    expect(checkPath('a\\b', [])).toContain('relative path')
    expect(checkPath('../outside.sh', [])).toBe('A path cannot have empty parts, “.” or “..”.')
    expect(checkPath('a//b', [])).not.toBeNull()
    expect(checkPath('SKILL.md', [])).toContain('SKILL.md is the skill itself')
    expect(checkPath('x.md', ['x.md'])).toContain('Another file already has this path')
  })

  test('a new skill’s SKILL.md keeps its description safely quoted', () => {
    expect(newSkillText('triage', '')).toBe('# triage\n')
    const text = newSkillText('triage', 'Say "hi" \\ bye')
    expect(text).toBe('---\ndescription: "Say \\"hi\\" \\\\ bye"\n---\n# triage\n')
    expect(frontMatter(text).props).toEqual([['description', 'Say "hi" \\ bye']])
  })
})

describe('markdown for reading', () => {
  test('headings (three levels at most), paragraphs, bullets and fenced code', () => {
    expect(blocksOf('# Title\nRead the **diff**\nfirst.\n\n- one\n* two\n\n```\ncode()\n```\n#### Deep')).toEqual([
      { kind: 'heading', level: 1, text: 'Title' },
      { kind: 'paragraph', text: 'Read the **diff** first.' },
      { kind: 'bullets', items: ['one', 'two'] },
      { kind: 'code', text: 'code()' },
      { kind: 'heading', level: 3, text: 'Deep' }
    ])
  })

  test('a table keeps its header and rows; pipes with no separator row are a paragraph', () => {
    expect(blocksOf('| Name | Owner |\n| --- | :-: |\n| nightly | platform |\n\nafter')).toEqual([
      { kind: 'table', head: ['Name', 'Owner'], rows: [['nightly', 'platform']] },
      { kind: 'paragraph', text: 'after' }
    ])
    expect(blocksOf('| just | pipes |')).toEqual([{ kind: 'paragraph', text: '| just | pipes |' }])
  })

  test('a bare address is a link, without the punctuation after it', () => {
    expect(spansOf('Read https://example.com/a_b/c*d. Then go.')).toEqual([
      { kind: 'text', text: 'Read ' },
      { kind: 'link', text: 'https://example.com/a_b/c*d' },
      { kind: 'text', text: '. Then go.' }
    ])
  })

  test('a path or address can break after each slash, and its parts are the text', () => {
    expect(breakable('https://a.org/b/c?d=1')).toEqual(['https:/', '/', 'a.org/', 'b/', 'c?d=1'])
    expect(breakable('plain')).toEqual(['plain'])
  })

  test('a long path is cut in the middle, keeping its end', () => {
    expect(middleCut('scripts/check.sh')).toEqual({ head: 'scripts/check.sh', tail: '' })
    const cut = middleCut('references/deeply/nested/folder/with-an-unreasonably-long-file-name-that-cannot-fit-in-a-row.md')
    expect(cut.tail).toBe('-fit-in-a-row.md')
    expect(cut.head + cut.tail).toBe('references/deeply/nested/folder/with-an-unreasonably-long-file-name-that-cannot-fit-in-a-row.md')
  })

  test('inline runs are text, never HTML', () => {
    expect(spansOf('Run `a <b>` **now** or *later*, <img src=x>')).toEqual([
      { kind: 'text', text: 'Run ' },
      { kind: 'code', text: 'a <b>' },
      { kind: 'text', text: ' ' },
      { kind: 'strong', text: 'now' },
      { kind: 'text', text: ' or ' },
      { kind: 'em', text: 'later' },
      { kind: 'text', text: ', <img src=x>' }
    ])
  })
})
