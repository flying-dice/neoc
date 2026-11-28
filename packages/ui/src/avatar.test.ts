import { describe, expect, test } from 'bun:test'
import { TINTS, avatarLook, initialsOf, squareOf, tintOf } from './avatar'
import { tokenInk } from './contrast'

describe('initials', () => {
  test('are the first letters of the first two words, in capitals', () => {
    expect(initialsOf('Ada Lovelace')).toBe('AL')
    expect(initialsOf('writer')).toBe('W')
    expect(initialsOf('  Ada   Lovelace  King ')).toBe('AL')
  })

  test('take a whole character, not half of one', () => {
    expect(initialsOf('🦊 fox')).toBe('🦊F')
    expect(initialsOf('élan vital')).toBe('ÉV')
  })

  test('of a blank name are none', () => {
    expect(initialsOf('   ')).toBe('')
  })
})

describe('the colour of a name', () => {
  test('is the same every time for the same name', () => {
    expect(tintOf('Grace Hopper')).toBe(tintOf('Grace Hopper'))
  })

  test('is one of the palette colours, and names get different ones', () => {
    const names = Array.from({ length: 48 }, (_, i) => `Person ${i}`)
    for (const name of names) expect(TINTS).toContain(tintOf(name))
    expect(new Set(names.map(tintOf)).size).toBeGreaterThan(6)
  })
})

describe('what an avatar shows', () => {
  const picture = 'data:image/png;base64,iVBORw0KGgo='

  test('is the picture when there is one', () => {
    expect(avatarLook('Ada', picture)).toEqual({ kind: 'picture', src: picture })
  })

  test('is the initials on the colour of the name when there is none', () => {
    const tint = tintOf('Ada Lovelace')
    for (const none of [undefined, null, ''])
      expect(avatarLook('Ada Lovelace', none)).toEqual({
        kind: 'initials',
        initials: 'AL',
        fill: `var(--ios-${tint})`,
        ink: tokenInk(`var(--ios-${tint})`)
      })
  })

  test('is the initials on the colour it names, with ink that reads on it', () => {
    expect(avatarLook('Ada', 'teal')).toMatchObject({ kind: 'initials', fill: 'var(--ios-teal)' })
    expect(avatarLook('Ada', '#FFFFFF')).toMatchObject({ fill: '#ffffff', ink: '#000000' })
    expect(avatarLook('Ada', '#000080')).toMatchObject({ fill: '#000080', ink: '#ffffff' })
  })

  test('is the icon it names, on the colour of the name', () => {
    expect(avatarLook('Coder', 'sparkles')).toMatchObject({
      kind: 'icon',
      icon: 'sparkles',
      fill: `var(--ios-${tintOf('Coder')})`
    })
  })

  test('is never a picture that is not a PNG, JPEG or WebP data: URL, nor any other text as markup', () => {
    for (const other of [
      'https://example.com/me.png',
      'data:image/svg+xml;base64,PHN2Zz4=',
      'data:image/png;base64,iVBOR"><script>',
      'javascript:alert(1)',
      'constructor'
    ])
      expect(avatarLook('Ada', other).kind).toBe('initials')
  })
})

describe('the square kept of a picture', () => {
  test('is the middle of a wide one', () => {
    expect(squareOf(400, 300)).toEqual({ x: 50, y: 0, side: 300 })
  })

  test('is the middle of a tall one', () => {
    expect(squareOf(300, 401)).toEqual({ x: 0, y: 50, side: 300 })
  })

  test('is the whole of a square one', () => {
    expect(squareOf(256, 256)).toEqual({ x: 0, y: 0, side: 256 })
  })
})
