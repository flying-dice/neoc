/**
 * A drag scrolls the screen wherever it starts (a phone, real touch scroll gestures through CDP, Chromium): on the skill
 * screen's segmented row, a property, a file row, Add File…, a heading, the body and a code block; and on a skills row.
 */
import { expect, test, type Page } from '@playwright/test'

test.use({ viewport: { width: 393, height: 852 }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

/** The scroll position of every visible scroll container, through shadow roots, summed. */
const scrolled = (page: Page): Promise<number> =>
  page.evaluate(() => {
    const all = (root: Document | ShadowRoot): Element[] => [...root.querySelectorAll('*')].flatMap((el) => [el, ...(el.shadowRoot ? all(el.shadowRoot) : [])])
    return all(document).filter((el) => (el as HTMLElement).checkVisibility()).reduce((sum, el) => sum + el.scrollTop, 0)
  })

async function open(page: Page, path: string[]): Promise<void> {
  await page.goto('/')
  for (const text of path) {
    await page.getByText(text, { exact: true }).locator('visible=true').first().tap()
    await page.waitForTimeout(500)
  }
}

/** A finger drags up 200 pt from the middle of the text. */
async function dragUpFrom(page: Page, text: string): Promise<void> {
  const box = await page.getByText(text, { exact: true }).locator('visible=true').first().boundingBox()
  if (!box) throw new Error(`${text} is not on screen`)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Input.synthesizeScrollGesture', { x: box.x + box.width / 2, y: Math.min(box.y + box.height / 2, 800), yDistance: -200, gestureSourceType: 'touch', speed: 800, preventFling: true })
  await page.waitForTimeout(300)
}

const cases: [string[], string[]][] = [
  [['All Skills', 'code-review'], ['Preview', 'Name', 'Description', 'Version', 'checklist.md', 'Add File…', 'Code review', 'Check']],
  [['All Skills', 'release-notes'], ['scripts/changes.sh > changes.txt']],
  [['All Skills'], ['code-review', '7 skills']]
]

for (const [path, starts] of cases)
  for (const start of starts)
    test(`${path.at(-1)}: a drag that starts on “${start}” scrolls`, async ({ page }) => {
      await open(page, path)
      const before = await scrolled(page)
      await dragUpFrom(page, start)
      expect(await scrolled(page)).toBeGreaterThan(before + 20)
    })
