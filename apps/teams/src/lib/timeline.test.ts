import { describe, expect, test } from 'bun:test'
import { dayLabel, rows } from './timeline'
import { message } from './samples'

const now = new Date('2026-06-09T12:00:00')
const local = (text: string): string => new Date(text).toISOString()

describe('a channel’s rows', () => {
  test('a line for each day, and one author’s messages within five minutes under one header', () => {
    const laid = rows(
      [
        message(1, 'grace', 'Yesterday', { created: local('2026-06-08T17:00:00') }),
        message(2, 'grace', 'Morning', { created: local('2026-06-09T09:00:00') }),
        message(3, 'grace', 'Still me', { created: local('2026-06-09T09:04:00') }),
        message(4, 'grace', 'Much later', { created: local('2026-06-09T09:30:00') }),
        message(5, 'ada', 'Me', { created: local('2026-06-09T09:31:00') }),
        message(6, 'agents:coder', 'could not', { created: local('2026-06-09T09:31:00'), kind: 'failure', run: 1 }),
        message(7, 'ada', 'Again', { created: local('2026-06-09T09:32:00') })
      ],
      now
    )
    expect(laid.map((row) => (row.kind === 'day' ? row.label : row.kind === 'failure' ? 'failure' : `${row.message.id}${row.first ? '*' : ''}`))).toEqual([
      'Yesterday',
      '1*',
      'Today',
      '2*',
      '3',
      '4*',
      '5*',
      'failure',
      '7*'
    ])
  })

  test('a day other than today and yesterday is named by its date, with its year when it is not this one', () => {
    expect(dayLabel(local('2026-06-01T10:00:00'), now)).toContain('June')
    expect(dayLabel(local('2026-06-01T10:00:00'), now)).not.toContain('2026')
    expect(dayLabel(local('2025-12-24T10:00:00'), now)).toContain('2025')
  })
})
