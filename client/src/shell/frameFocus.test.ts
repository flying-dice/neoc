import { describe, expect, test } from 'bun:test'
import { focusFrame } from './frameFocus'

const body = {}
const frame = (): { frame: { contentWindow: { focus(): void } | null }; focused(): number } => {
  let focused = 0
  return { frame: { contentWindow: { focus: () => void focused++ } }, focused: () => focused }
}
const element = (): Element => ({ closest: () => null }) as unknown as Element

describe('the frame takes the keyboard once it is ready', () => {
  test('when nothing holds it (the standalone page: the body has focus), the frame is focused', () => {
    const f = frame()
    expect(focusFrame(f.frame, { activeElement: body as never, body })).toBe(true)
    expect(f.focused()).toBe(1)
    expect(focusFrame(f.frame, { activeElement: null, body })).toBe(true)
  })
  test('focus that is somewhere meaningful (a field, a dialog) is left where it is', () => {
    const f = frame()
    expect(focusFrame(f.frame, { activeElement: element(), body })).toBe(false)
    expect(f.focused()).toBe(0)
  })
  test('focus on the frame’s own window (system search put it there while the app was opening) yields to the frame', () => {
    const f = frame()
    const ownWindow = element()
    const inWindow = {
      ...f.frame,
      closest: (selector: string) => (selector === '[role="dialog"]' ? ownWindow : null)
    }
    expect(focusFrame(inWindow, { activeElement: ownWindow, body })).toBe(true)
    expect(f.focused()).toBe(1)
    // another window's focus is still somewhere meaningful
    expect(focusFrame(inWindow, { activeElement: element(), body })).toBe(false)
    expect(f.focused()).toBe(1)
  })
  test('a frame with no window yet is not an error', () => {
    expect(focusFrame({ contentWindow: null }, { activeElement: null, body })).toBe(true)
  })
})
