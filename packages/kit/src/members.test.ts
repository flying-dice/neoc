import { describe, expect, test } from 'bun:test'
import {
  described,
  lookUp,
  standing,
  UNKNOWN,
  whoIs,
  whoOf,
  type Member,
  type Who
} from './members'

const ADA: Member = {
  id: 'u-ada',
  kind: 'user',
  name: 'Ada Lovelace',
  avatar: 'indigo',
  state: 'active'
}
const LINUS: Member = { id: 'u-linus', kind: 'user', name: 'Linus Torvalds', state: 'deactivated' }
const BUILDER: Member = {
  id: 'projects:builder',
  kind: 'agent',
  name: 'Builder',
  avatar: 'sparkles',
  state: 'active'
}
const RETIRED: Member = { id: 'agents:old', kind: 'agent', name: 'Retired', state: 'deactivated' }
const DIRECTORY = new Map([ADA, LINUS, BUILDER, RETIRED].map((m) => [m.id, m]))

describe('a member as an app shows them', () => {
  test('has their name and avatar, and says whether they are an agent', () => {
    expect(whoOf(ADA)).toEqual({
      id: 'u-ada',
      name: 'Ada Lovelace',
      avatar: 'indigo',
      agent: false,
      state: 'active'
    })
    expect(whoOf(BUILDER)).toMatchObject({ agent: true, avatar: 'sparkles' })
  })

  test('without an avatar has an empty one', () => {
    expect(whoOf(LINUS).avatar).toBe('')
  })
})

describe('looking a member up', () => {
  test('finds them as they are now: one no longer active keeps their name', () => {
    expect(lookUp(DIRECTORY, BUILDER.id)).toEqual(whoOf(BUILDER))
    expect(lookUp(DIRECTORY, LINUS.id)).toMatchObject({
      name: 'Linus Torvalds',
      state: 'deactivated'
    })
  })

  test('of an id that names nobody now is the unknown member', () => {
    const gone: Who = {
      id: 'agents:gone',
      name: UNKNOWN,
      avatar: 'person',
      agent: false,
      state: 'unknown'
    }
    expect(lookUp(DIRECTORY, 'agents:gone')).toEqual(gone)
    expect(whoIs(DIRECTORY, 'agents:gone')).toEqual(gone)
    expect(UNKNOWN).toBe('Unknown member')
  })

  test('without an id is nobody', () => {
    expect(lookUp(DIRECTORY, undefined)).toBeUndefined()
    expect(lookUp(DIRECTORY, '')).toBeUndefined()
  })
})

describe('how a member is said', () => {
  test('is their name alone for an active person', () => {
    expect(standing(whoOf(ADA))).toBe('')
    expect(described(whoOf(ADA))).toBe('Ada Lovelace')
  })

  test('says an agent is one, and who is no longer active', () => {
    expect(described(whoOf(BUILDER))).toBe('Builder, an agent')
    expect(described(whoOf(LINUS))).toBe('Linus Torvalds, no longer active')
    expect(standing(whoOf(RETIRED))).toBe('an agent, no longer active')
  })

  test('of the unknown member is that it is unknown, and nothing more', () => {
    const gone = whoIs(DIRECTORY, 'agents:gone')
    expect(standing(gone)).toBe('')
    expect(described(gone)).toBe('Unknown member')
  })
})
