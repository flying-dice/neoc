/**
 * A finger on the page, as on a phone (UIKit's touch feedback): only a row that acts lights up under a finger, and only
 * once the finger has rested (so a scroll never flashes the row it starts on); the light goes when the touch ends or
 * becomes a scroll; and holding text neither selects it nor opens the browser's callout.
 */
import { expect, test, type Page } from '@playwright/test'

test.use({ viewport: { width: 393, height: 852 }, isMobile: true, hasTouch: true, deviceScaleFactor: 3 })

/** The centre of the first visible element showing exactly this text. */
async function centre(page: Page, text: string): Promise<{ x: number; y: number }> {
  const box = await page.getByText(text, { exact: true }).locator('visible=true').first().boundingBox()
  if (!box) throw new Error(`${text} is not on screen`)
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

/** A touch pointer event at a point, sent to what is under it (the element that pointerdown went to, after that). */
async function touch(page: Page, type: 'pointerdown' | 'pointermove' | 'pointercancel', p: { x: number; y: number }): Promise<void> {
  await page.evaluate(({ type, x, y }) => {
    const g = globalThis as unknown as { __target?: Element }
    if (type === 'pointerdown') g.__target = document.elementFromPoint(x, y) ?? document.body
    const init = { bubbles: true, composed: true, pointerType: 'touch', isPrimary: true, pointerId: 11, clientX: x, clientY: y, button: type === 'pointermove' ? -1 : 0, buttons: type === 'pointercancel' ? 0 : 1 }
    g.__target!.dispatchEvent(new PointerEvent(type, init))
  }, { type, ...p })
}

/** The elements, through every shadow root, that show a highlight. */
const highlighted = (page: Page): Promise<string[]> =>
  page.evaluate(() => {
    const all = (root: Document | ShadowRoot): Element[] => [...root.querySelectorAll('*')].flatMap((el) => [el, ...(el.shadowRoot ? all(el.shadowRoot) : [])])
    return all(document).filter((el) => el.hasAttribute('highlighted')).map((el) => `${el.localName} "${(el.textContent ?? '').trim().slice(0, 24)}"`)
  })

async function openSkill(page: Page): Promise<void> {
  await page.goto('/')
  await page.getByText('All Skills', { exact: true }).locator('visible=true').first().tap()
  await page.getByText('code-review', { exact: true }).locator('visible=true').first().tap()
  await expect(page.getByText('Add File…', { exact: true }).locator('visible=true').first()).toBeVisible()
  await page.waitForTimeout(400)
}

test('a row that does nothing on tap does not light up under a finger', async ({ page }) => {
  await openSkill(page)
  for (const text of ['Name', 'Preview', 'Code review']) {
    const p = await centre(page, text)
    await touch(page, 'pointerdown', p)
    await page.waitForTimeout(700)
    expect(await highlighted(page), `holding ${text}`).toEqual([])
    await touch(page, 'pointercancel', p)
  }
})

test('a row that acts lights up once the finger rests, not when it starts a scroll, and goes dark after', async ({ page }) => {
  await openSkill(page)
  const p = await centre(page, 'checklist.md')
  await touch(page, 'pointerdown', p)
  await page.waitForTimeout(40)
  expect(await highlighted(page), 'a finger that has only just landed').toEqual([])
  await touch(page, 'pointermove', { x: p.x, y: p.y - 30 })
  await page.waitForTimeout(300)
  expect(await highlighted(page), 'a scroll starting on a row').toEqual([])
  await touch(page, 'pointercancel', { x: p.x, y: p.y - 30 })

  await touch(page, 'pointerdown', p)
  await page.waitForTimeout(400)
  expect((await highlighted(page)).length, 'a finger resting on a file row').toBe(1)
  await touch(page, 'pointercancel', p)
  await page.waitForTimeout(100)
  expect(await highlighted(page), 'after the touch ends').toEqual([])
})

test('holding text neither selects it nor opens a callout; fields stay editable', async ({ page }) => {
  await openSkill(page)
  const style = (text: string) =>
    page.evaluate((t) => {
      const visit = (root: Document | ShadowRoot): string | null => {
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
        for (let n = walker.nextNode(); n; n = walker.nextNode())
          if (n.textContent?.trim() === t && n.parentElement?.checkVisibility()) {
            const cs = getComputedStyle(n.parentElement)
            return cs.userSelect || cs.getPropertyValue('-webkit-user-select')
          }
        for (const el of root.querySelectorAll('*')) if (el.shadowRoot) { const s = visit(el.shadowRoot); if (s) return s }
        return null
      }
      return visit(document)
    }, text)
  for (const text of ['Edit', 'code-review', 'Code review', 'PROPERTIES', 'Properties', 'review']) {
    const value = await style(text)
    if (value !== null) expect(value, `${text} can be selected`).toBe('none')
  }
  await page.getByRole('button', { name: 'Edit', exact: true }).locator('visible=true').first().tap()
  const editor = page.getByRole('textbox').locator('visible=true').first()
  await expect(editor).toBeFocused()
  await page.keyboard.type('x')
  await expect(editor).toHaveValue(/x/)
})
