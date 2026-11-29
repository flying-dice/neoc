/**
 * `ui-action-sheet` in the embedded frame: the keyboard, Escape, where the focus goes, a click outside, the choice event,
 * and the two forms (a popover from its anchor in a regular window, the bottom sheet in a compact one).
 */
import type { Page } from '@playwright/test'
import { startFrameServer, type FrameServer } from './frame-server'
import { expect, test } from '../../../e2e/fixtures'

let server: FrameServer
test.beforeAll(async () => {
  server = await startFrameServer()
})
test.afterAll(() => server.close())

/** A page with a Cancel button at the top left of the window, and a sheet that points at it. */
async function ask(page: Page, width: number, attrs: Record<string, string> = {}): Promise<void> {
  await page.setViewportSize({ width, height: 600 })
  await page.goto(`${server.origin}/frame`)
  await page.evaluate((extra) => {
    // built as nodes, not markup (scripts/check-boundaries.ts)
    const make = (tag: string, set: Record<string, string>, text = ''): HTMLElement => {
      const el = document.createElement(tag)
      for (const [name, value] of Object.entries(set)) el.setAttribute(name, value)
      el.textContent = text
      return document.body.appendChild(el)
    }
    make(
      'ui-button',
      {
        id: 'cancel-form',
        'data-testid': 'ask',
        variant: 'gray',
        style: 'position:fixed;left:40px;top:40px'
      },
      'Cancel'
    )
    make(
      'ui-button',
      { 'data-testid': 'elsewhere', style: 'position:fixed;left:40px;top:300px' },
      'Elsewhere'
    )
    const sheet = make('ui-action-sheet', {
      'data-testid': 'sheet',
      anchor: 'cancel-form',
      heading: 'You have unsaved changes.',
      ...extra
    }) as HTMLElement & { options: unknown }
    sheet.options = [
      { value: 'keep', label: 'Keep Editing' },
      { value: 'discard', label: 'Discard Changes', destructive: true }
    ]
    const w = window as unknown as { log: string[] }
    w.log = []
    for (const type of ['choose', 'cancel'])
      sheet.addEventListener(type, (e) =>
        w.log.push(`${type}:${(e as CustomEvent).detail?.value ?? ''}`)
      )
    document
      .querySelector('[data-testid=ask]')!
      .addEventListener('click', () => ((sheet as unknown as { open: boolean }).open = true))
  }, attrs)
}

const log = (page: Page): Promise<string[]> =>
  page.evaluate(() => (window as unknown as { log: string[] }).log)
/** The element with the focus, through the shadow roots: its test id, or its tag. */
const focused = (page: Page): Promise<string> =>
  page.evaluate(() => {
    let at = document.activeElement
    while (at?.shadowRoot?.activeElement) {
      const inner = at.shadowRoot.activeElement
      if ((at as HTMLElement).dataset?.testid && at.tagName !== 'UI-ACTION-SHEET') break
      at = inner
    }
    return (at as HTMLElement | null)?.dataset?.testid ?? at?.tagName ?? ''
  })

test.describe('a regular-width window: a popover from the anchor', () => {
  test.beforeEach(async ({ page }) => ask(page, 1000))

  test('it opens next to the anchor, red choice first, focus on the safe one, without Cancel or a scrim', async ({
    page
  }) => {
    await page.getByTestId('ask').click()
    const sheet = page.getByTestId('sheet')
    await expect(page.getByTestId('sheet-discard')).toBeVisible()
    await expect(page.getByTestId('sheet-cancel')).toHaveCount(0)
    const buttons = sheet.locator('ui-button')
    await expect(buttons).toHaveText(['Discard Changes', 'Keep Editing'])
    expect(await focused(page)).toBe('sheet-keep')
    const r = await page.evaluate(() => {
      const pop = document
        .querySelector('ui-action-sheet')!
        .shadowRoot!.querySelector('.pop .card')!
        .getBoundingClientRect()
      const a = document.querySelector('[data-testid=ask]')!.getBoundingClientRect()
      return { top: pop.top, left: pop.left, aBottom: a.bottom, aTop: a.top, aLeft: a.left }
    })
    // below the anchor, not over it
    expect(r.top).toBeGreaterThanOrEqual(r.aBottom)
    // red, as a destructive choice is
    const red = await page.evaluate(() => {
      const b = document
        .querySelector('ui-action-sheet')!
        .shadowRoot!.querySelector('[data-testid=sheet-discard]')!
        .shadowRoot!.querySelector('button')!
      return getComputedStyle(b).color
    })
    expect(red).not.toBe(
      await page.evaluate(
        () =>
          getComputedStyle(
            document
              .querySelector('ui-action-sheet')!
              .shadowRoot!.querySelector('[data-testid=sheet-keep]')!
              .shadowRoot!.querySelector('button')!
          ).color
      )
    )
    // the page behind is not dimmed or inert: it is a popover
    expect(
      await page.evaluate(() =>
        document.querySelector('ui-action-sheet')!.shadowRoot!.querySelector('dialog')
      )
    ).toBeNull()
  })

  test('Tab and the arrow keys stay inside the sheet', async ({ page }) => {
    await page.getByTestId('ask').click()
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    const seen: string[] = []
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press('Tab')
      seen.push(await focused(page))
    }
    expect(new Set(seen)).toEqual(new Set(['sheet-discard', 'sheet-keep']))
    await page.keyboard.press('ArrowUp')
    expect(await focused(page)).toBe('sheet-discard')
    await page.keyboard.press('ArrowDown')
    expect(await focused(page)).toBe('sheet-keep')
  })

  test('Escape cancels once, closes the sheet and puts the focus back on the anchor', async ({
    page
  }) => {
    await page.getByTestId('ask').focus()
    await page.keyboard.press('Enter')
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    await page.keyboard.press('Escape')
    expect(await log(page)).toEqual(['cancel:'])
    await expect(page.getByTestId('sheet-keep')).toBeHidden()
    expect(await focused(page)).toBe('ask')
  })

  test('opened with the focus elsewhere (a field), Escape and Keep Editing put it back there, not on the anchor', async ({
    page
  }) => {
    await page.getByTestId('elsewhere').focus()
    await page.evaluate(() => {
      const sheet = document.querySelector('ui-action-sheet') as HTMLElement & { open: boolean }
      sheet.open = true
    })
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    await page.keyboard.press('Escape')
    await expect(page.getByTestId('sheet-keep')).toBeHidden()
    expect(await focused(page)).toBe('elsewhere')
    await page.evaluate(() => {
      const sheet = document.querySelector('ui-action-sheet') as HTMLElement & { open: boolean }
      sheet.open = true
    })
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    await page.keyboard.press('Enter')
    await expect(page.getByTestId('sheet-keep')).toBeHidden()
    expect(await focused(page)).toBe('elsewhere')
  })

  test('a click outside cancels and does nothing else, not even on the anchor (which would open it again)', async ({
    page
  }) => {
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-keep')).toBeVisible()
    await page.getByTestId('ask').click()
    expect(await log(page)).toEqual(['cancel:'])
    await expect(page.getByTestId('sheet-keep')).toBeHidden()
    expect(
      await page.evaluate(
        () => (document.querySelector('ui-action-sheet') as HTMLElement & { open: boolean }).open
      )
    ).toBe(false)
    // the click after it is an ordinary click again
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-keep')).toBeVisible()
  })

  test('a click outside on another control cancels and presses nothing', async ({ page }) => {
    await page.evaluate(() => {
      const w = window as unknown as { log: string[] }
      document
        .querySelector('[data-testid=elsewhere]')!
        .addEventListener('click', () => w.log.push('elsewhere'))
    })
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-keep')).toBeVisible()
    await page.getByTestId('elsewhere').click()
    expect(await log(page)).toEqual(['cancel:'])
  })

  test('a choice raises choose with its value, closes the sheet and returns the focus', async ({
    page
  }) => {
    await page.getByTestId('ask').click()
    await page.getByTestId('sheet-discard').click()
    expect(await log(page)).toEqual(['choose:discard'])
    await expect(page.getByTestId('sheet-keep')).toBeHidden()
    expect(await focused(page)).toBe('ask')
    // by keyboard: Return on the focused choice
    await page.getByTestId('ask').focus()
    await page.keyboard.press('Enter')
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    await page.keyboard.press('Enter')
    expect(await log(page)).toEqual(['choose:discard', 'choose:keep'])
  })

  test('it becomes the bottom sheet when the window narrows while it is open', async ({ page }) => {
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-cancel')).toHaveCount(0)
    await page.setViewportSize({ width: 375, height: 600 })
    await expect(page.getByTestId('sheet-cancel')).toBeVisible()
    await page.getByTestId('sheet-cancel').click()
    expect(await log(page)).toEqual(['cancel:'])
  })
})

test.describe('a compact window: the bottom sheet', () => {
  test.beforeEach(async ({ page }) => ask(page, 375))

  test('it rises from the bottom over the dimmed page, with Cancel last and the focus on the safe choice', async ({
    page
  }) => {
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-cancel')).toBeVisible()
    await expect(page.locator('ui-action-sheet ui-button')).toHaveText([
      'Discard Changes',
      'Keep Editing',
      'Cancel'
    ])
    expect(await focused(page)).toBe('sheet-keep')
    const info = await page.evaluate(() => {
      const dialog = document.querySelector('ui-action-sheet')!.shadowRoot!.querySelector('dialog')!
      const cancel = dialog.querySelector('.cancel')!.getBoundingClientRect()
      return {
        modal: dialog.matches(':modal'),
        backdrop: getComputedStyle(dialog, '::backdrop').backgroundColor,
        bottom: cancel.bottom,
        height: window.innerHeight
      }
    })
    expect(info.modal).toBe(true)
    expect(info.backdrop).not.toBe('rgba(0, 0, 0, 0)')
    expect(info.height - info.bottom).toBeLessThan(24)
  })

  test('Tab never leaves it, Escape is Cancel and the focus goes back', async ({ page }) => {
    await page.getByTestId('ask').focus()
    await page.keyboard.press('Enter')
    await expect.poll(() => focused(page)).toBe('sheet-keep')
    const seen = new Set<string>()
    for (let i = 0; i < 8; i++) {
      await page.keyboard.press('Tab')
      seen.add(await focused(page))
    }
    expect(seen).toEqual(new Set(['sheet-discard', 'sheet-keep', 'sheet-cancel']))
    await page.keyboard.press('Escape')
    expect(await log(page)).toEqual(['cancel:'])
    expect(await focused(page)).toBe('ask')
  })

  test('a click on the dimmed page is Cancel; Cancel and a choice answer as they say', async ({
    page
  }) => {
    await page.getByTestId('ask').click()
    await expect(page.getByTestId('sheet-keep')).toBeVisible()
    await page.mouse.click(200, 40)
    expect(await log(page)).toEqual(['cancel:'])
    await page.getByTestId('ask').click()
    await page.getByTestId('sheet-cancel').click()
    await page.getByTestId('ask').click()
    await page.getByTestId('sheet-discard').click()
    expect(await log(page)).toEqual(['cancel:', 'cancel:', 'choose:discard'])
  })
})

test('`compact` forces the bottom form in a wide window', async ({ page }) => {
  await ask(page, 1000, { compact: '' })
  await page.getByTestId('ask').click()
  await expect(page.getByTestId('sheet-cancel')).toBeVisible()
})
