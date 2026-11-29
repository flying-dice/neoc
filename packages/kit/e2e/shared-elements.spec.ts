/**
 * The alert, the split view, the text area and the picker in an app frame (sandboxed, opaque origin, the frame's policy),
 * driven by a real keyboard and a real window size: what a story's simulated events cannot show.
 */
import { startFrameServer, type FrameServer } from './frame-server'
import type { Page } from '@playwright/test'
import { expect, test } from '../../../e2e/fixtures'

let server: FrameServer

test.beforeAll(async () => {
  server = await startFrameServer()
})
test.afterAll(() => server.close())

/** An element to build in the page: its tag, its attributes, and its text or the elements in it. */
interface Built {
  tag: string
  attrs?: Record<string, string>
  text?: string
  children?: Built[]
}
const el = (
  tag: string,
  attrs: Record<string, string> = {},
  inside: string | Built[] = []
): Built =>
  typeof inside === 'string' ? { tag, attrs, text: inside } : { tag, attrs, children: inside }

/** Replaces the page's body with `built` and keeps every event named in `events` of the element `[data-testid=id]`. */
const stage = (page: Page, built: Built[], id: string, events: string[]): Promise<void> =>
  page.evaluate(
    ({ built, id, events }) => {
      const w = window as unknown as { heard: string[] }
      w.heard = []
      const make = (b: Built): HTMLElement => {
        const node = document.createElement(b.tag)
        for (const [name, value] of Object.entries(b.attrs ?? {})) node.setAttribute(name, value)
        if (b.text !== undefined) node.textContent = b.text
        node.append(...(b.children ?? []).map(make))
        return node
      }
      document.body.replaceChildren(...built.map(make))
      const target = document.querySelector(`[data-testid=${id}]`)
      for (const type of events) target?.addEventListener(type, () => w.heard.push(type))
    },
    { built, id, events }
  )
const heard = (page: Page): Promise<string[]> =>
  page.evaluate(() => (window as unknown as { heard: string[] }).heard)

test('an alert stacks its answers when a word does not fit its half, the one that goes ahead on top', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-alert', {
        'data-testid': 'alert',
        open: '',
        destructive: '',
        heading: 'Force Terminate?',
        message: 'Unsaved work is lost.',
        'action-label': 'Force Terminate'
      })
    ],
    'alert',
    []
  )
  const cancel = page.getByTestId('alert-cancel')
  const confirm = page.getByTestId('alert-confirm')
  const box = async (l: typeof cancel): Promise<{ x: number; y: number; width: number }> =>
    (await l.boundingBox())!
  await expect(cancel).toBeFocused()
  // at the default size both words fit: side by side, Cancel leading
  expect((await box(cancel)).y).toBe((await box(confirm)).y)
  expect((await box(cancel)).x).toBeLessThan((await box(confirm)).x)
  // larger text: the word no longer fits its half, so they stack with the action on top, whole width, none cut
  await page.evaluate(() => document.documentElement.style.setProperty('--text-scale', '1.25'))
  await page.getByTestId('alert').evaluate((el) => {
    const alert = el as HTMLElement & { open: boolean }
    alert.open = false
    alert.open = true
  })
  await expect(cancel).toBeFocused()
  expect((await box(confirm)).y).toBeLessThan((await box(cancel)).y)
  expect((await box(confirm)).width).toBe((await box(cancel)).width)
  await page.keyboard.press('Tab')
  await expect(confirm).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(cancel).toBeFocused()
})

test('an alert keeps the keyboard inside and the page behind it still, answers Cancel to Escape every time, and gives the focus back', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-button', { 'data-testid': 'ask' }, 'Delete List'),
      el('ui-button', { 'data-testid': 'behind' }, 'Behind'),
      el('ui-alert', {
        'data-testid': 'alert',
        destructive: '',
        heading: 'Delete Work?',
        message: 'Its todos are deleted with it.',
        'action-label': 'Delete'
      })
    ],
    'alert',
    ['confirm', 'cancel']
  )
  await page.evaluate(() => {
    const alert = document.querySelector('ui-alert') as HTMLElement & { open: boolean }
    document
      .querySelector('[data-testid=ask]')
      ?.addEventListener('click', () => (alert.open = true))
    document
      .querySelector('[data-testid=behind]')
      ?.addEventListener('click', () =>
        (window as unknown as { heard: string[] }).heard.push('behind')
      )
  })
  const alert = page.getByTestId('alert')
  const dialog = alert.getByRole('alertdialog', { name: 'Delete Work?' })
  const cancel = page.getByTestId('alert-cancel')
  const confirm = page.getByTestId('alert-confirm')

  // three times over: the browser closes a dialog itself when Escape is pressed twice with nothing between
  for (let round = 0; round < 3; round++) {
    await page.getByTestId('ask').focus()
    await page.keyboard.press('Enter')
    await expect(dialog).toBeVisible()
    await expect(dialog).toHaveAccessibleDescription('Its todos are deleted with it.')
    // the answer that deletes nothing has the focus, and Tab goes round the two answers only
    await expect(cancel).toBeFocused()
    await page.keyboard.press('Tab')
    await expect(confirm).toBeFocused()
    // and round: after the last answer Tab is the first again, never the page behind
    await page.keyboard.press('Tab')
    await expect(cancel).toBeFocused()
    await page.keyboard.press('Shift+Tab')
    await expect(confirm).toBeFocused()
    await page.keyboard.press('Shift+Tab')
    await expect(cancel).toBeFocused()
    await expect(page.getByTestId('behind')).not.toBeFocused()
    // the page behind is inert: a click on it reaches nothing
    await page
      .getByTestId('behind')
      .click({ force: true, timeout: 2000 })
      .catch(() => undefined)
    await page.keyboard.press('Escape')
    await expect(dialog).toBeHidden()
    await expect(page.getByTestId('ask')).toBeFocused()
  }
  expect(await heard(page)).toEqual(['cancel', 'cancel', 'cancel'])

  // Return on the answer in front is Cancel; the other answer goes ahead, once
  await page.keyboard.press('Enter')
  await expect(cancel).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(dialog).toBeHidden()
  await page.keyboard.press('Enter')
  await expect(cancel).toBeFocused()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(dialog).toBeHidden()
  await expect(page.getByTestId('ask')).toBeFocused()
  expect(await heard(page)).toEqual(['cancel', 'cancel', 'cancel', 'cancel', 'confirm'])

  // the browser's own request to close (a back gesture) is Cancel too, once
  await page.keyboard.press('Enter')
  await expect(cancel).toBeFocused()
  await dialog.evaluate((el) => el.dispatchEvent(new Event('cancel', { cancelable: true })))
  await expect(dialog).toBeHidden()
  await expect(page.getByTestId('ask')).toBeFocused()
  expect((await heard(page)).slice(5)).toEqual(['cancel'])

  // what holds it is hidden while it is open (a column of a split view went out of front): nobody can see the
  // question, so it is answered Cancel and the page is not left inert
  await page.keyboard.press('Enter')
  await expect(cancel).toBeFocused()
  await alert.evaluate((el) => (el.parentElement!.hidden = true))
  await expect.poll(async () => (await heard(page)).slice(6)).toEqual(['cancel'])
  await expect(alert).toHaveJSProperty('open', false)
  await alert.evaluate((el) => (el.parentElement!.hidden = false))
  await expect(dialog).toBeHidden()
  await page.getByTestId('ask').focus()

  // taken out of the page while open (the app stopped asking for another reason): the focus still goes back, and
  // nothing was answered
  await page.keyboard.press('Enter')
  await expect(cancel).toBeFocused()
  await alert.evaluate((el) => el.remove())
  await expect(page.getByTestId('ask')).toBeFocused()
  expect((await heard(page)).slice(7)).toEqual([])
  expect(
    await page.evaluate(() => (window as unknown as { violations: string[] }).violations)
  ).toEqual([])
})

test('a split view shows one column under 700 wide and every column from 700, whatever the app', async ({
  page
}) => {
  await page.setViewportSize({ width: 900, height: 500 })
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-split-view', { 'data-testid': 'split', style: 'height:300px' }, [
        el('div', { slot: 'sidebar', 'data-testid': 'sidebar' }, [
          el('button', { 'data-testid': 'row' }, 'A row')
        ]),
        el('div', { 'data-testid': 'detail' }, [
          el('button', { 'data-testid': 'back' }, 'Back'),
          el('button', { 'data-testid': 'other' }, 'Other')
        ])
      ]),
      el('button', { 'data-testid': 'outside' }, 'Outside')
    ],
    'split',
    ['collapsedchange']
  )
  await page.evaluate(() => (document.body.style.margin = '0'))
  const split = page.getByTestId('split')
  await expect(page.getByTestId('sidebar')).toBeVisible()
  await expect(page.getByTestId('detail')).toBeVisible()

  await page.setViewportSize({ width: 699, height: 500 })
  await expect(split).toHaveAttribute('collapsed')
  await expect(page.getByTestId('sidebar')).toBeVisible()
  await expect(page.getByTestId('detail')).toBeHidden()
  // the keyboard is on a row of the sidebar when the app shows the detail: the focus goes with it, and comes back
  await page.getByTestId('row').focus()
  await split.evaluate((el) => ((el as HTMLElement & { column: string }).column = 'detail'))
  await expect(page.getByTestId('sidebar')).toBeHidden()
  await expect(page.getByTestId('detail')).toBeVisible()
  // into the column that came: its first control (its Back)
  await expect(page.getByTestId('back')).toBeFocused()
  // and back to the row it came from
  await split.evaluate((el) => ((el as HTMLElement & { column: string }).column = 'sidebar'))
  await expect(page.getByTestId('row')).toBeFocused()
  // a focus the app puts in the column itself, after setting `column`, stays
  await split.evaluate((el) => {
    ;(el as HTMLElement & { column: string }).column = 'detail'
    setTimeout(() => document.querySelector<HTMLElement>('[data-testid=other]')?.focus(), 0)
  })
  await expect(page.getByTestId('other')).toBeFocused()
  await page.waitForTimeout(100)
  await expect(page.getByTestId('other')).toBeFocused()
  await split.evaluate((el) => ((el as HTMLElement & { column: string }).column = 'sidebar'))
  await expect(page.getByTestId('row')).toBeFocused()
  // with the focus elsewhere in the page, a change of column takes none
  await page.getByTestId('outside').focus()
  await split.evaluate((el) => ((el as HTMLElement & { column: string }).column = 'detail'))
  await expect(page.getByTestId('detail')).toBeVisible()
  await expect(page.getByTestId('outside')).toBeFocused()

  await page.setViewportSize({ width: 700, height: 500 })
  await expect(split).not.toHaveAttribute('collapsed')
  await expect(page.getByTestId('sidebar')).toBeVisible()
  await expect(page.getByTestId('detail')).toBeVisible()
  expect(await heard(page)).toEqual(['collapsedchange', 'collapsedchange'])

  // a view made in a narrow window is collapsed from its first frame: it is measured when it is put in the page
  await page.setViewportSize({ width: 600, height: 500 })
  const collapsedAtOnce = await page.evaluate(() => {
    const view = document.createElement('ui-split-view')
    document.body.append(view)
    return view.hasAttribute('collapsed')
  })
  expect(collapsedAtOnce).toBe(true)
})

test('a text field and a text area take the focus from focus(), and the family of the element', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('style', {}, '.mono { font-family: var(--font-mono) }'),
      el('ui-text-field', { 'data-testid': 'field', label: 'Name', class: 'mono' }),
      el('ui-text-area', { 'data-testid': 'area', label: 'Notes', class: 'mono' })
    ],
    'field',
    []
  )
  for (const [id, inner] of [
    ['field', 'input'],
    ['area', 'textarea']
  ] as const) {
    const host = page.getByTestId(id)
    await host.evaluate((e) => (e as HTMLElement).focus())
    expect(
      await host.evaluate((e, tag) => e.shadowRoot?.activeElement?.localName === tag, inner)
    ).toBe(true)
    // the input draws the family the element was given, and the type of a field otherwise
    const families = await host.evaluate((e, tag) => {
      const inside = getComputedStyle(e.shadowRoot!.querySelector(tag)!)
      return [inside.fontFamily, getComputedStyle(e).fontFamily, inside.fontSize]
    }, inner)
    expect(families[0]).toBe(families[1])
    expect(families[0]).toContain('Consolas')
    expect(families[2]).toBe('17px')
  }
})

test('a row draws its own text beside a whitespace node, keeps a long value and a long title in its box, and is pressed by its text', async ({
  page
}) => {
  await page.setViewportSize({ width: 360, height: 600 })
  await page.goto(`${server.origin}/frame`)
  await page.evaluate(() => {
    document.body.style.margin = '0'
    const make = (tag: string, set: Record<string, string> = {}, text = ''): HTMLElement => {
      const node = document.createElement(tag)
      for (const [name, value] of Object.entries(set)) node.setAttribute(name, value)
      node.textContent = text
      return node
    }
    const list = make('ui-list', { label: 'rows', style: 'width:340px' })
    // 1: a space between a leading child and a trailing one, as a template leaves it
    const spaced = make('ui-row', { 'data-testid': 'spaced', heading: 'Spaced', subheading: 'Sub' })
    spaced.append(
      make('span', { slot: 'leading' }, '*'),
      ' ',
      make('ui-button', { slot: 'trailing' }, 'Go')
    )
    // 2: a long value
    const long = make('ui-row', {
      'data-testid': 'long',
      heading: 'Defined In',
      value: '/usr/lib/systemd/system/some-very-long-service-name.service.d/override.conf'
    })
    // 3: a long title in a narrow row
    const title = make('ui-row', {
      'data-testid': 'title',
      heading: 'Recently Deleted Items From Every Notebook'
    })
    // 4: a tappable row with its own content and a button in it
    const own = make('ui-row', { 'data-testid': 'own', tappable: '' })
    own.append(
      make('div', { 'data-testid': 'own-text' }, 'The row text'),
      make('ui-button', { 'data-testid': 'own-button' }, 'Edit')
    )
    list.append(spaced, long, title, own)
    document.body.replaceChildren(list)
    const w = window as unknown as { pressed: number; edited: number }
    w.pressed = 0
    w.edited = 0
    own.addEventListener('press', () => w.pressed++)
    own.querySelector('ui-button')!.addEventListener('click', () => w.edited++)
  })
  const box = (id: string): Promise<{ x: number; y: number; width: number; height: number }> =>
    page.getByTestId(id).evaluate((e) => e.getBoundingClientRect().toJSON())
  // the row's own heading is drawn, not replaced by the whitespace
  await expect(page.getByTestId('spaced').getByText('Spaced')).toBeVisible()
  await expect(page.getByTestId('spaced').getByText('Sub')).toBeVisible()
  // a long value wraps inside the row: nothing spills past the list's box, and the title keeps its place
  const list = await page.locator('ui-list').evaluate((e) => e.getBoundingClientRect().toJSON())
  const longRow = await box('long')
  expect(longRow.x + longRow.width).toBeLessThanOrEqual(list.x + list.width + 1)
  expect(
    await page
      .getByTestId('long')
      .evaluate(
        (e) =>
          e.scrollWidth <= e.clientWidth + 1 &&
          e.shadowRoot!.querySelector('.value')!.getBoundingClientRect().right <=
            e.getBoundingClientRect().right + 1
      )
  ).toBe(true)
  await expect(page.getByTestId('long').getByText('Defined In')).toBeVisible()
  // a long title wraps to two lines before it is cut
  const lines = await page.getByTestId('title').evaluate((e) => {
    const t = e.shadowRoot!.querySelector('.title') as HTMLElement
    return Math.round(t.getBoundingClientRect().height / parseFloat(getComputedStyle(t).lineHeight))
  })
  expect(lines).toBe(2)
  // Tab reaches the row's own button before the button slotted in it
  await page
    .getByTestId('title')
    .evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  await page.evaluate(() =>
    document.querySelector<HTMLElement>('[data-testid=spaced] ui-button')!.focus()
  )
  await page.keyboard.press('Tab')
  expect(await page.evaluate(() => document.activeElement?.getAttribute('data-testid'))).toBe('own')
  await page.keyboard.press('Tab')
  expect(await page.evaluate(() => document.activeElement?.getAttribute('data-testid'))).toBe(
    'own-button'
  )
  // a tap on the row's text presses the row; a tap on the button in it is the button's
  await page.getByTestId('own-text').click()
  await page.getByTestId('own-button').click()
  expect(
    await page.evaluate(() => (window as unknown as { pressed: number; edited: number }).pressed)
  ).toBe(1)
  expect(
    await page.evaluate(() => (window as unknown as { pressed: number; edited: number }).edited)
  ).toBe(1)
})

test('a plain action in a banner holds 4.5:1 on the fill of every tone, in both themes', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  const tones = ['info', 'success', 'warning', 'error']
  await stage(
    page,
    tones.map((tone) =>
      el('ui-banner', { 'data-testid': tone, tone, heading: tone }, [
        el('ui-button', { slot: 'action', variant: 'plain', size: 'small' }, 'Retry')
      ])
    ),
    'info',
    []
  )
  for (const theme of ['light', 'dark']) {
    await page.evaluate((t) => document.documentElement.setAttribute('data-theme', t), theme)
    for (const tone of tones) {
      const ratio = await page.getByTestId(tone).evaluate((banner) => {
        // the computed colour of a colour-mix is in another colour space: a canvas reads it as sRGB
        const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
        const rgb = (c: string): number[] => {
          ctx.clearRect(0, 0, 1, 1)
          ctx.fillStyle = c
          ctx.fillRect(0, 0, 1, 1)
          return [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3)
        }
        const lum = (c: number[]): number => {
          const [r, g, b] = c.map((v) => {
            const x = v / 255
            return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4
          })
          return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!
        }
        const face = banner.shadowRoot!.querySelector('.banner')!
        const inner = banner.querySelector('ui-button')!.shadowRoot!.querySelector('button')!
        const bg = lum(rgb(getComputedStyle(face).backgroundColor))
        const fg = lum(rgb(getComputedStyle(inner).color))
        return (Math.max(bg, fg) + 0.05) / (Math.min(bg, fg) + 0.05)
      })
      expect(ratio, `${tone} in ${theme}`).toBeGreaterThanOrEqual(4.5)
    }
  }
})

test('a segmented control is a 44 pt target in its whole height, and its track is opaque under Reduce Transparency', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-segmented', {
        'data-testid': 'seg',
        label: 'View',
        value: 'a',
        options: JSON.stringify([
          { value: 'a', label: 'Write' },
          { value: 'b', label: 'Read' }
        ])
      })
    ],
    'seg',
    ['change']
  )
  const seg = page.getByTestId('seg')
  expect((await seg.boundingBox())!.height).toBeGreaterThanOrEqual(44)
  // a press 7 pt above the drawn segment (inside the 44 pt box) is a press on it
  const read = (await page.getByTestId('seg-b').boundingBox())!
  await page.mouse.click(read.x + read.width / 2, read.y - 7)
  await expect(seg).toHaveAttribute('value', 'b')
  // the track is opaque with Reduce Transparency, as the bar it sits in must be
  await page.evaluate(() => document.documentElement.classList.add('reduce-transparency'))
  const alpha = await seg.evaluate((e) => {
    const c = getComputedStyle(e.shadowRoot!.querySelector('.group')!).backgroundColor
    const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
    ctx.fillStyle = c
    ctx.fillRect(0, 0, 1, 1)
    return ctx.getImageData(0, 0, 1, 1).data[3]
  })
  expect(alpha).toBe(255)
})

test('a picker draws one focus ring, round its field, so a section cannot cut a second one', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(page, [el('ui-picker', { 'data-testid': 'picker', label: 'Style' })], 'picker', [])
  await page.keyboard.press('Tab')
  const outline = await page
    .getByTestId('picker')
    .evaluate((e) => getComputedStyle(e.shadowRoot!.querySelector('select')!).outlineStyle)
  expect(outline).toBe('none')
  const ring = await page
    .getByTestId('picker')
    .evaluate(
      (e) => getComputedStyle(e.shadowRoot!.querySelector('.box')!, '::before').outlineStyle
    )
  expect(ring).toBe('solid')
})

test('an icon with a name that is not in the set says so once in the console', async ({ page }) => {
  const warnings: string[] = []
  page.on('console', (m) => {
    if (m.type() === 'warning') warnings.push(m.text())
  })
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-icon', { name: 'gearshape.2' }),
      el('ui-icon', { name: 'gearshape.2' }),
      el('ui-icon', { name: 'gear' }),
      el('ui-icon', {})
    ],
    'none',
    []
  )
  await expect.poll(() => warnings.filter((w) => w.includes('gearshape.2')).length).toBe(1)
  expect(warnings.filter((w) => w.includes('"gear"') || w.includes('""'))).toEqual([])
})

test('an empty state titles itself in Headline, never larger than the pane title above it', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('ui-empty-state', {
        'data-testid': 'empty',
        heading: 'No Notes',
        message: 'Tap the pen to write one.'
      })
    ],
    'empty',
    []
  )
  const size = await page
    .getByTestId('empty')
    .evaluate((e) => getComputedStyle(e.shadowRoot!.querySelector('h2')!).fontSize)
  const headline = await page.evaluate(() => {
    const probe = document.createElement('span')
    probe.style.font = 'var(--type-headline)'
    document.body.append(probe)
    return getComputedStyle(probe).fontSize
  })
  expect(size).toBe(headline)
})

test('a text area takes lines without submitting its form, and a picker takes a choice; both tell the form', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [
      el('form', { 'data-testid': 'form' }, [
        el('ui-text-area', { 'data-testid': 'area', name: 'notes', label: 'Notes', required: '' }),
        el('ui-picker', { 'data-testid': 'picker', name: 'folder', label: 'Folder', value: '1' })
      ])
    ],
    'form',
    ['submit', 'input', 'change']
  )
  await page.evaluate(() => {
    const picker = document.querySelector('ui-picker') as HTMLElement & { options: unknown }
    picker.options = [
      { value: '1', label: 'Notes' },
      { value: '2', label: 'Work' }
    ]
    document.querySelector('form')?.addEventListener('submit', (e) => e.preventDefault())
  })
  const entries = (): Promise<[string, FormDataEntryValue][]> =>
    page.evaluate(() => [...new FormData(document.querySelector('form') as HTMLFormElement)])
  const valid = (): Promise<boolean> =>
    page.evaluate(() => (document.querySelector('form') as HTMLFormElement).checkValidity())

  expect(await valid()).toBe(false) // the text is required
  await page.getByTestId('area').focus()
  await page.keyboard.type('Milk')
  await page.keyboard.press('Enter')
  await page.keyboard.type('Bread')
  await page.keyboard.press('Tab') // leaving the field commits the text: change
  await expect(page.getByTestId('picker').locator('select')).toBeFocused()
  expect(await valid()).toBe(true)
  expect(await entries()).toEqual([
    ['notes', 'Milk\nBread'],
    ['folder', '1']
  ])
  const before = await heard(page)
  expect(before).not.toContain('submit')
  expect(before.filter((type) => type === 'change')).toEqual(['change'])

  await page.getByTestId('picker').locator('select').selectOption({ label: 'Work' })
  expect(await entries()).toEqual([
    ['notes', 'Milk\nBread'],
    ['folder', '2']
  ])
  expect((await heard(page)).filter((type) => type === 'change')).toEqual(['change', 'change'])
  // a choice is also heard as `input`, as typing in a field is: one more than the keys typed
  expect((await heard(page)).filter((type) => type === 'input')).toEqual(
    Array.from('Milk\nBread!', () => 'input')
  )
})

test('with hit, every part of a picker is the select: a tap at its edge opens the menu, as one in the middle does', async ({
  page
}) => {
  await page.goto(`${server.origin}/frame`)
  await stage(
    page,
    [el('ui-picker', { 'data-testid': 'picker', label: 'Folder', hit: '', style: 'margin:40px' })],
    'picker',
    []
  )
  const at = await page.evaluate(async () => {
    const picker = document.querySelector('ui-picker') as HTMLElement & {
      options: unknown
      updateComplete: Promise<unknown>
    }
    picker.options = [{ value: '1', label: 'Notes' }]
    await picker.updateComplete
    const select = picker.shadowRoot!.querySelector('select')!
    select.addEventListener('mousedown', (e) => {
      e.preventDefault() // the menu itself is the system's: what is checked is that the select is what was pressed
      ;(window as unknown as { heard: string[] }).heard.push('select')
    })
    const r = picker.getBoundingClientRect()
    return { left: r.left, top: r.top, width: r.width, height: r.height }
  })
  expect(at.height).toBe(44)
  for (const y of [2, at.height / 2, at.height - 2])
    await page.mouse.click(at.left + at.width / 2, at.top + y)
  expect(await heard(page)).toEqual(['select', 'select', 'select'])
})
