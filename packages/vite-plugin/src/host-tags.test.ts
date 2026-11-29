import { expect, test } from 'bun:test'
import { hostTags } from './index.ts'

const sources = (kit?: boolean): unknown[] => hostTags(kit).map((t) => t.attrs?.src ?? t.attrs?.href)

test("an app's page gets the kit's sheet and elements, and the bridge", () => {
  expect(sources()).toEqual(['/kit/tokens.css', '/kit/kit.js', '/apps/bridge.js'])
})

test('an app that leaves the kit out gets only the bridge: none of the shell\'s base styles reach its page', () => {
  expect(sources(false)).toEqual(['/apps/bridge.js'])
})
