/**
 * What the window reads out of a skill, with no UI: its front matter (Properties, tags and version), a small Markdown
 * block parser for the reading view, the rules a name or a path is checked against before it is sent, and the words a
 * row says. Ported from the design's prototype (requirements/prototype/Skills.swift), whose self-test these follow.
 */
type Skill = VosApp.Skills.Skill
type SkillFile = VosApp.Skills.SkillFile

/** The file every skill has: its text. It is edited but never renamed or deleted. */
export const SKILL_MD = 'SKILL.md'

/** What the backend takes (openrpc.json); the description's limit is the sheet's own. */
export const LIMITS = { name: 64, text: 200_000, path: 500, description: 1000 } as const

const byName = (a: string, b: string): number => a.localeCompare(b, 'en', { numeric: true, sensitivity: 'base' })

/** A skill's files in reading order: SKILL.md first, then the others by path. */
export function filesOf(skill: Skill): SkillFile[] {
  return [{ path: SKILL_MD, text: skill.text }, ...othersOf(skill)]
}

/** A skill's files besides its SKILL.md, by path. */
export const othersOf = (skill: Skill): SkillFile[] => [...skill.files].sort((a, b) => byName(a.path, b.path))

/** The skills by name. */
export const sortedSkills = (skills: readonly Skill[]): Skill[] => [...skills].sort((a, b) => byName(a.name, b.name))

/** The file of a skill at `path` (SKILL.md included), or undefined. */
export function fileOf(skill: Skill, path: string): SkillFile | undefined {
  return path === SKILL_MD ? { path, text: skill.text } : skill.files.find((f) => f.path === path)
}

export interface FrontMatter {
  /** Each top-level key and its value as one line, in order. */
  props: [key: string, value: string][]
  /** The text after the front matter. */
  body: string
}

/** One double-quoted YAML scalar: read to the closing quote, honouring `\"` and `\\`; undefined when never closed. */
function doubleQuoted(value: string): string | undefined {
  let out = ''
  let escaped = false
  for (const ch of value.slice(1)) {
    if (escaped) {
      out += ch
      escaped = false
    } else if (ch === '\\') escaped = true
    else if (ch === '"') return out
    else out += ch
  }
  return undefined
}

/** One front-matter value as written on its line: unquoted, and with a comment after a plain one taken off. */
function scalar(raw: string): string {
  const v = raw.trim()
  if (v.startsWith('"')) return doubleQuoted(v) ?? v
  if (v.startsWith("'")) {
    const close = v.indexOf("'", 1)
    if (close > 0) return v.slice(1, close)
  }
  const comment = v.indexOf(' #')
  return comment >= 0 ? v.slice(0, comment).trim() : v
}

/**
 * The front matter of a SKILL.md (the lines between the `---` it starts with and the next `---`) and the body after
 * it. A block list is kept as `a, b`; a folded or literal value (`>`, `|`) is its indented lines joined by spaces. Text
 * with no front matter, or one never closed, is all body.
 */
export function frontMatter(text: string): FrontMatter {
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  if (lines[0]?.trim() !== '---') return { props: [], body: text }
  const end = lines.findIndex((l, i) => i > 0 && l.trim() === '---')
  if (end < 0) return { props: [], body: text }
  const props: [string, string][] = []
  for (let i = 1; i < end; i++) {
    const line = lines[i] ?? ''
    const colon = line.indexOf(':')
    if (colon < 0 || line.startsWith(' ') || line.startsWith('#')) continue
    const key = line.slice(0, colon)
    let value = line.slice(colon + 1).trim()
    const next = lines[i + 1]?.trim() ?? ''
    if (value === '' && i + 1 < end && next.startsWith('- ')) {
      const items: string[] = []
      let j = i + 1
      for (; j < end && (lines[j] ?? '').trim().startsWith('- '); j++) items.push((lines[j] ?? '').trim().slice(2))
      value = items.join(', ')
      i = j - 1
    } else if (['>', '|', '>-', '|-'].includes(value)) {
      const parts: string[] = []
      let j = i + 1
      for (; j < end && ((lines[j] ?? '').startsWith(' ') || lines[j] === ''); j++) parts.push((lines[j] ?? '').trim())
      value = parts.filter((p) => p !== '').join(' ')
      i = j - 1
    } else value = scalar(value)
    props.push([key, value])
  }
  return { props, body: lines.slice(end + 1).join('\n').replace(/^\n+|\n+$/g, '') }
}

const propOf = (text: string, key: string): string => frontMatter(text).props.find(([k]) => k === key)?.[1] ?? ''

/** A skill's tags: its front matter's `tags`, from a flow list, a block list or a comma-separated line, lower case. */
export function tagsOf(text: string): string[] {
  let v = propOf(text, 'tags')
  if (v.startsWith('[') && v.endsWith(']')) v = v.slice(1, -1)
  return v
    .split(',')
    .map((t) => t.trim().replace(/^["']+|["']+$/g, '').trim().toLowerCase())
    .filter((t) => t !== '')
}

/** A skill's version: its front matter's `version`, empty when it has none. */
export const versionOf = (text: string): string => propOf(text, 'version')

/** Every tag in use, by name, with how many skills carry it. */
export function tagCounts(skills: readonly Skill[]): { tag: string; count: number }[] {
  const counts = new Map<string, number>()
  for (const s of skills) for (const t of new Set(tagsOf(s.text))) counts.set(t, (counts.get(t) ?? 0) + 1)
  return [...counts].map(([tag, count]) => ({ tag, count })).sort((a, b) => byName(a.tag, b.tag))
}

/** What a skill's row says under its name: its tags, then how many other files it has. */
export function metaOf(skill: Skill): string {
  const n = skill.files.length
  return [...tagsOf(skill.text), n === 0 ? 'No files' : `${n} ${n === 1 ? 'file' : 'files'}`].join(' · ')
}

/** What a file's row says under its path: how many lines it has. */
export function linesOf(file: SkillFile): string {
  const n = file.text === '' ? 0 : file.text.split('\n').length
  return n === 0 ? 'Empty' : `${n} ${n === 1 ? 'line' : 'lines'}`
}

/**
 * A path split for a middle cut (decision 009): the head is cut with an ellipsis where it must, the tail (its last
 * characters, so `.md` and the end of the name) always shows. A short path is all head.
 */
export function middleCut(path: string, tail = 16): { head: string; tail: string } {
  return path.length <= tail * 2 ? { head: path, tail: '' } : { head: path.slice(0, -tail), tail: path.slice(-tail) }
}

/**
 * Text cut after each `/`, so a path or an address can break there (a `<wbr>` between the parts) before it has to
 * break inside a word, as the design's text does. The parts joined are the text.
 */
export const breakable = (text: string): string[] => text.split(/(?<=\/)/)

export const isMarkdown = (path: string): boolean => path.toLowerCase().endsWith('.md')

/** The Framework7 Icons glyph of a file, by its kind. */
export function glyphOf(path: string): string {
  if (path === SKILL_MD) return 'doc_text_fill'
  if (path.endsWith('.sh')) return 'chevron_left_slash_chevron_right'
  if (isMarkdown(path)) return 'doc_richtext'
  return 'doc_plaintext'
}

/** A stable tile colour for a skill, from its name: an index into the nine tile colours. */
export function tileIndex(name: string): number {
  let h = 0
  for (const ch of name) h = (h * 31 + (ch.codePointAt(0) ?? 0)) % 10_007
  return h % 9
}

/** A front-matter key as Properties shows it: words in title case. */
export const keyLabel = (key: string): string => key.replace(/[-_]/g, ' ').replace(/\b\p{L}/gu, (c) => c.toUpperCase())

/** The first problem with a skill's name, in one sentence; null when there is none. Blank only gates the button. */
export function checkName(raw: string, others: readonly string[]): string | null {
  const n = raw.trim()
  if (n === '') return null
  if (n.length > LIMITS.name) return `Use ${LIMITS.name} characters or fewer.`
  if (!/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(n)) return 'Start with a letter or digit, then use letters, digits, “.”, “_” or “-”, like release-notes.'
  if (others.includes(n)) return `There is a skill named “${n}” already.`
  return null
}

/** The first problem with a file's path in its skill, in one sentence; null when there is none. */
export function checkPath(raw: string, others: readonly string[]): string | null {
  const p = raw.trim()
  if (p === '') return null
  if (p.length > LIMITS.path) return `Use ${LIMITS.path} characters or fewer.`
  if (p.startsWith('/') || p.includes('\\')) return 'Use a relative path with “/” between folders, like scripts/check.sh.'
  if (p.split('/').some((part) => part === '' || part === '.' || part === '..')) return 'A path cannot have empty parts, “.” or “..”.'
  if (p === SKILL_MD) return 'SKILL.md is the skill itself. Choose another path.'
  if (others.includes(p)) return 'Another file already has this path. Try another, like scripts/check-2.sh.'
  return null
}

/** A new skill's SKILL.md: its description, when given, kept safely as quoted front matter, then a heading. */
export function newSkillText(name: string, description: string): string {
  const d = description.trim()
  const quoted = d.replace(/\\/g, '\\\\').replace(/"/g, '\\"')
  return `${d === '' ? '' : `---\ndescription: "${quoted}"\n---\n`}# ${name}\n`
}

/** A block of the reading view's Markdown. */
export type Block =
  | { kind: 'heading'; level: 1 | 2 | 3; text: string }
  | { kind: 'paragraph'; text: string }
  | { kind: 'bullets'; items: string[] }
  | { kind: 'code'; text: string }
  | { kind: 'table'; head: string[]; rows: string[][] }

/** The cells of a Markdown table row (`| a | b |`). */
const cellsOf = (line: string): string[] =>
  line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((c) => c.trim())

/** A table's separator row (`| --- | :-: |`). */
const isSeparator = (line: string): boolean => /^\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?$/.test(line.trim())

/** Headings, bullet lists, fenced code, tables and paragraphs: as much Markdown as a skill needs to be read. */
export function blocksOf(md: string): Block[] {
  const out: Block[] = []
  let para: string[] = []
  let items: string[] = []
  let code: string[] = []
  let table: string[] = []
  let inCode = false
  const flushPara = (): void => {
    if (para.length) out.push({ kind: 'paragraph', text: para.join(' ') })
    para = []
  }
  const flushItems = (): void => {
    if (items.length) out.push({ kind: 'bullets', items })
    items = []
  }
  const flushTable = (): void => {
    if (table.length >= 2 && isSeparator(table[1]!)) out.push({ kind: 'table', head: cellsOf(table[0]!), rows: table.slice(2).map(cellsOf) })
    else if (table.length) para.push(...table.map((l) => l.trim()))
    table = []
  }
  for (const line of md.replace(/\r\n/g, '\n').split('\n')) {
    if (line.startsWith('```')) {
      if (inCode) {
        out.push({ kind: 'code', text: code.join('\n') })
        code = []
      } else {
        flushPara()
        flushItems()
      }
      inCode = !inCode
      continue
    }
    if (inCode) {
      code.push(line)
      continue
    }
    const t = line.trim()
    if (t.startsWith('|')) {
      flushPara()
      flushItems()
      table.push(t)
      continue
    }
    flushTable()
    if (t === '') {
      flushPara()
      flushItems()
      continue
    }
    const heading = /^(#{1,6}) (.*)$/.exec(t)
    if (heading) {
      flushPara()
      flushItems()
      out.push({ kind: 'heading', level: Math.min(heading[1]!.length, 3) as 1 | 2 | 3, text: heading[2]! })
      continue
    }
    if (t.startsWith('- ') || t.startsWith('* ')) {
      flushPara()
      items.push(t.slice(2))
      continue
    }
    flushItems()
    para.push(t)
  }
  if (inCode) out.push({ kind: 'code', text: code.join('\n') })
  flushTable()
  flushPara()
  flushItems()
  return out
}

/** A run of inline text: plain, `**strong**`, `*emphasis*`, `` `code` `` or a bare `https://` address. */
export interface Span {
  kind: 'text' | 'strong' | 'em' | 'code' | 'link'
  text: string
}

/** The inline runs of a line of Markdown. Nothing here is HTML: each run is rendered as text. */
export function spansOf(text: string): Span[] {
  const out: Span[] = []
  // an address ends before trailing punctuation (`see https://x.org/a.` links `https://x.org/a`)
  const re = /(https?:\/\/[^\s<>()]*[^\s<>().,;:!?'"])|`([^`]+)`|\*\*([^*]+)\*\*|__([^_]+)__|\*([^*]+)\*|_([^_]+)_/g
  let last = 0
  for (let m = re.exec(text); m; m = re.exec(text)) {
    if (m.index > last) out.push({ kind: 'text', text: text.slice(last, m.index) })
    if (m[1] !== undefined) out.push({ kind: 'link', text: m[1] })
    else if (m[2] !== undefined) out.push({ kind: 'code', text: m[2] })
    else if (m[3] !== undefined || m[4] !== undefined) out.push({ kind: 'strong', text: (m[3] ?? m[4])! })
    else out.push({ kind: 'em', text: (m[5] ?? m[6])! })
    last = m.index + m[0].length
  }
  if (last < text.length) out.push({ kind: 'text', text: text.slice(last) })
  return out
}
