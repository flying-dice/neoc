/**
 * Mentions in a message. A message keeps each mention as a reference, `<@memberId>`, and the ids it mentions; the page
 * writes each as the member's name as it is now, highlighted (more strongly when it is the person reading). While a
 * message is typed, `@` opens a list of who can be mentioned: what is picked is written `@Name` in the field, and
 * becomes a reference when the message is sent.
 */
import type { Who } from '@vos/kit/members'

const TOKEN = /<@([^<>\s]+)>/g

/** A piece of a message's text: words as they are, or a mention of a member. */
export type Segment = { text: string } | { mention: string }

/** The text of a message in pieces: a reference to a member it mentions is a mention, anything else is words. */
export function segments(text: string, mentions: readonly string[]): Segment[] {
  const out: Segment[] = []
  let from = 0
  for (const match of text.matchAll(TOKEN)) {
    const id = match[1] ?? ''
    if (!mentions.includes(id)) continue
    if (match.index > from) out.push({ text: text.slice(from, match.index) })
    out.push({ mention: id })
    from = match.index + match[0].length
  }
  if (from < text.length) out.push({ text: text.slice(from) })
  return out
}

/** A message's text with each mention written `@Name`: how it reads aloud, and in a notification. */
export function plain(text: string, mentions: readonly string[], nameOf: (id: string) => string): string {
  return segments(text, mentions)
    .map((s) => ('mention' in s ? `@${nameOf(s.mention)}` : s.text))
    .join('')
}

/** Where a mention of the reader links to, and anyone else's: the page styles the two, and follows neither. */
export const MENTION = '#mention'
export const MENTION_OF_ME = '#mention-me'

/** `text` with what Markdown would read as its own markup escaped, so a name is drawn as it is. */
const escaped = (text: string): string => text.replace(/[\\`*_{}[\]()#+\-.!<>|~&]/g, (c) => `\\${c}`)

/**
 * An agent's text, which is drawn as Markdown, with each mention a link to `MENTION` (or `MENTION_OF_ME` for `me`)
 * named `@Name`: Markdown's own safe link, which the page styles as a mention.
 */
export function markdownWithMentions(text: string, mentions: readonly string[], nameOf: (id: string) => string, me: string | undefined): string {
  return segments(text, mentions)
    .map((s) => ('mention' in s ? `[@${escaped(nameOf(s.mention))}](${s.mention === me ? MENTION_OF_ME : MENTION})` : s.text))
    .join('')
}

/** Whether `char` goes on with a word: a mention starts and ends where a word does. */
const wordy = (char: string | undefined): boolean => char !== undefined && /[\p{L}\p{N}_]/u.test(char)

/**
 * The text to send: each `@Name` of someone picked from the list made a reference, the longest name first (so
 * `@Ada Lovelace` is not taken for `@Ada`). Any other `@Name` is left for the backend, which knows everyone's.
 */
export function referenced(draft: string, picked: readonly Pick<Who, 'id' | 'name'>[]): string {
  const names = [...picked].sort((a, b) => b.name.length - a.name.length)
  let out = ''
  let from = 0
  for (let at = draft.indexOf('@'); at !== -1; at = draft.indexOf('@', at + 1)) {
    if (at < from || wordy(draft[at - 1])) continue
    const found = names.find((p) => p.name !== '' && draft.startsWith(p.name, at + 1) && !wordy(draft[at + 1 + p.name.length]))
    if (!found) continue
    out += `${draft.slice(from, at)}<@${found.id}>`
    from = at + 1 + found.name.length
  }
  return out + draft.slice(from)
}

/** A mention being typed: where its `@` is, and what follows it up to the caret. */
export interface Typing {
  at: number
  query: string
}

/** The longest name looked for after an `@`, in characters: past it, the `@` is no mention being typed. */
const QUERY_MAX = 40

/** The mention being typed at `caret`, if one is: an `@` where a word starts, and no line break since. */
export function typing(draft: string, caret: number): Typing | null {
  const before = draft.slice(0, caret)
  const at = before.lastIndexOf('@')
  if (at === -1 || wordy(before[at - 1])) return null
  const query = before.slice(at + 1)
  if (query.includes('\n') || query.length > QUERY_MAX || query.startsWith(' ')) return null
  return { at, query }
}

/** A group of the mention list: what it is called, and who is in it. */
export interface MentionGroup {
  label: string
  options: Who[]
}

/** Whether `who` is meant by `query`: their name, or a word of it, starts with what was typed. */
export function matches(who: Pick<Who, 'name'>, query: string): boolean {
  const wanted = query.trim().toLocaleLowerCase()
  if (wanted === '') return true
  const name = who.name.toLocaleLowerCase()
  return name.startsWith(wanted) || name.split(/\s+/).some((word) => word.startsWith(wanted))
}

/** The field's text with the mention being typed replaced by `@Name ` of who was picked, and where the caret goes. */
export function pick(draft: string, mention: Typing, who: Pick<Who, 'name'>): { draft: string; caret: number } {
  const end = mention.at + 1 + mention.query.length
  const inserted = `@${who.name} `
  const rest = draft.slice(end).replace(/^ /, '')
  return { draft: draft.slice(0, mention.at) + inserted + rest, caret: mention.at + inserted.length }
}
