import { expect, test } from 'bun:test'
import { moment } from './dates'

test('a moment reads as a day and a time', () => {
  // local time: the same text wherever the test runs
  expect(moment(new Date(2026, 5, 9, 9, 41).toISOString(), 'en-GB')).toBe('9 June 2026 at 09:41')
})

test('text that is not a moment reads as nothing', () => {
  expect(moment('soon', 'en-GB')).toBe('')
})

test('a moment follows the language it is read in', () => {
  const at = new Date(2026, 5, 9, 21, 41).toISOString()
  expect(moment(at, 'en-US')).toContain('June 9, 2026')
  expect(moment(at, 'de-DE')).toContain('9. Juni 2026')
})
