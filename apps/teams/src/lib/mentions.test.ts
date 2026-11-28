import { describe, expect, test } from 'bun:test'
import { markdownWithMentions, matches, pick, plain, referenced, segments, typing } from './mentions'

const names: Record<string, string> = { ada: 'Ada Lovelace', coder: 'Coder', odd: 'A*b [c]' }
const nameOf = (id: string): string => names[id] ?? 'Unknown member'

describe('a message’s mentions', () => {
  test('a reference to a member it mentions is a mention; any other text is words', () => {
    expect(segments('Hi <@ada>, ask <@coder>. <@nobody> stays', ['ada', 'coder'])).toEqual([
      { text: 'Hi ' },
      { mention: 'ada' },
      { text: ', ask ' },
      { mention: 'coder' },
      { text: '. <@nobody> stays' }
    ])
    expect(plain('Hi <@ada>', ['ada'], nameOf)).toBe('Hi @Ada Lovelace')
  })

  test('an agent’s Markdown has each mention as a link to a place in the page, the name escaped, the reader’s apart', () => {
    expect(markdownWithMentions('**Done** <@ada> and <@odd>', ['ada', 'odd'], nameOf, 'ada')).toBe(
      '**Done** [@Ada Lovelace](#mention-me) and [@A\\*b \\[c\\]](#mention)'
    )
  })
})

describe('typing a mention', () => {
  test('an @ where a word starts, up to the caret, with no line break since, is a mention being typed', () => {
    expect(typing('Hi @Ad', 6)).toEqual({ at: 3, query: 'Ad' })
    expect(typing('@', 1)).toEqual({ at: 0, query: '' })
    expect(typing('Hi @Ada Lo', 10)).toEqual({ at: 3, query: 'Ada Lo' })
    expect(typing('mail ada@example.com', 20)).toBeNull()
    expect(typing('@Ada\nnext', 9)).toBeNull()
    expect(typing('@ Ada', 5)).toBeNull()
  })

  test('a name, or a word of it, that starts with what was typed is meant', () => {
    expect(matches({ name: 'Ada Lovelace' }, 'lov')).toBe(true)
    expect(matches({ name: 'Ada Lovelace' }, 'ada l')).toBe(true)
    expect(matches({ name: 'Coder' }, 'x')).toBe(false)
    expect(matches({ name: 'Coder' }, '')).toBe(true)
  })

  test('picking writes `@Name ` in place of what was typed, and puts the caret after it', () => {
    expect(pick('Hi @Ad, how', { at: 3, query: 'Ad' }, { name: 'Ada Lovelace' })).toEqual({ draft: 'Hi @Ada Lovelace , how', caret: 17 })
    expect(pick('@co x', { at: 0, query: 'co' }, { name: 'Coder' })).toEqual({ draft: '@Coder x', caret: 7 })
  })

  test('each `@Name` of who was picked is sent as a reference, the longest name first; the rest is left as typed', () => {
    const picked = [
      { id: 'a', name: 'Ada' },
      { id: 'al', name: 'Ada Lovelace' }
    ]
    expect(referenced('@Ada Lovelace and @Ada, not x@Ada or @Adam', picked)).toBe('<@al> and <@a>, not x@Ada or @Adam')
    expect(referenced('no mentions', picked)).toBe('no mentions')
  })
})
