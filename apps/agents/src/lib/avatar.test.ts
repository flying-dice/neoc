import { describe, expect, test } from 'bun:test'
import { squareOf } from './avatar'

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
