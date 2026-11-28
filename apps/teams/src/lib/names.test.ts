import { describe, expect, test } from 'bun:test'
import { doing } from './activity'
import { nameProblem } from './names'

describe('a channel’s name', () => {
  test('letters, digits and dashes, 1 to 80 characters; blank says nothing until it is sent', () => {
    expect(nameProblem('design-2026')).toBeNull()
    expect(nameProblem('équipe')).toBeNull()
    expect(nameProblem('')).toBeNull()
    expect(nameProblem('two words')).toBe('Use letters, digits and dashes, with no spaces.')
    expect(nameProblem('#general')).toBe('Use letters, digits and dashes, with no spaces.')
    expect(nameProblem('a'.repeat(81))).toBe('At most 80 characters.')
  })
})

describe('what an agent is doing', () => {
  test('in the words the line over the composer says', () => {
    expect(doing('Coder', { activity: 'reading' })).toBe('Coder is reading the channel…')
    expect(doing('Coder', { activity: 'thinking' })).toBe('Coder is thinking…')
    expect(doing('Coder', { activity: 'tool', detail: 'Read notes.md' })).toBe('Coder is using Read notes.md…')
    expect(doing('Coder', { activity: 'tool' })).toBe('Coder is using a tool…')
    expect(doing('Coder', { activity: 'writing' })).toBe('Coder is writing…')
    expect(doing('Coder', { activity: 'waiting' })).toBe('Coder is waiting for permission in Agents…')
  })
})
