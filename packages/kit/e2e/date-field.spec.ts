/**
 * `ui-date-field` in the embedded frame: it behaves in a form as a native date input does (the ISO value, `required`,
 * `min` and `max`, reset, disabled), takes typed digits and raises `change`, and its capsule is in the tint while the
 * chooser is open. (The system's chooser itself is the browser's, outside the page: it cannot be driven here.)
 */
import type { Locator, Page } from '@playwright/test'
import { startFrameServer, type FrameServer } from './frame-server'
import { expect, test } from '../../../e2e/fixtures'

let server: FrameServer
test.beforeAll(async () => {
  server = await startFrameServer()
})
test.afterAll(() => server.close())

/** A form with a date field, built from attributes. */
async function build(page: Page, attrs: Record<string, string>): Promise<void> {
  await page.goto(`${server.origin}/frame`)
  await page.evaluate((extra) => {
    // built as nodes, not markup (scripts/check-boundaries.ts)
    const form = document.body.appendChild(document.createElement('form'))
    form.id = 'f'
    const field = form.appendChild(document.createElement('ui-date-field'))
    const set = { id: 'd', 'data-testid': 'date', name: 'due', label: 'Due date', ...extra }
    for (const [name, value] of Object.entries(set)) field.setAttribute(name, value)
    const w = window as unknown as { log: string[] }
    w.log = []
    for (const type of ['input', 'change'])
      document
        .getElementById('d')!
        .addEventListener(type, () =>
          w.log.push(type + ':' + (document.getElementById('d') as HTMLInputElement).value)
        )
  }, attrs)
  await page.evaluate(
    () =>
      (document.getElementById('d') as unknown as { updateComplete: Promise<unknown> })
        .updateComplete
  )
}

const data = (page: Page): Promise<[string, string][]> =>
  page.evaluate(
    () => [...new FormData(document.getElementById('f') as HTMLFormElement)] as [string, string][]
  )
const field = (page: Page): Locator => page.locator('#d')

test('the value is an ISO date: in the form data, shown as the day in the capsule, and nothing while empty', async ({
  page
}) => {
  await build(page, { value: '2026-11-28' })
  expect(await data(page)).toEqual([['due', '2026-11-28']])
  await expect(field(page)).toContainText('2026')
  expect(await page.evaluate(() => (document.getElementById('d') as HTMLInputElement).value)).toBe(
    '2026-11-28'
  )
  await page.evaluate(() => ((document.getElementById('d') as HTMLInputElement).value = ''))
  await expect(field(page)).toContainText('No Date')
  expect(await data(page)).toEqual([])
  // a value that is no date is no date
  await page.evaluate(
    () => ((document.getElementById('d') as HTMLInputElement).value = '2026-02-30')
  )
  await expect(field(page)).toContainText('No Date')
  expect(await data(page)).toEqual([])
})

test('the capsule is drawn 34 pt high in a 44 pt field, and the placeholder can be changed', async ({
  page
}) => {
  await build(page, { placeholder: 'Add Date' })
  await expect(field(page)).toContainText('Add Date')
  const size = await page.evaluate(() => {
    const el = document.getElementById('d')!
    return {
      host: el.getBoundingClientRect().height,
      capsule: el.shadowRoot!.querySelector('.capsule')!.getBoundingClientRect().height
    }
  })
  expect(size).toEqual({ host: 44, capsule: 34 })
})

test('required, min and max take part in validation', async ({ page }) => {
  await build(page, { required: '', min: '2026-11-01', max: '2026-12-31' })
  const state = (): Promise<{ valid: boolean; missing: boolean; under: boolean; over: boolean }> =>
    page.evaluate(() => {
      const el = document.getElementById('d') as HTMLInputElement
      return {
        valid: el.checkValidity(),
        missing: el.validity.valueMissing,
        under: el.validity.rangeUnderflow,
        over: el.validity.rangeOverflow
      }
    })
  expect(await state()).toMatchObject({ valid: false, missing: true })
  const set = async (v: string): Promise<void> => {
    await page.evaluate((v) => ((document.getElementById('d') as HTMLInputElement).value = v), v)
    await page.evaluate(
      () =>
        (document.getElementById('d') as unknown as { updateComplete: Promise<unknown> })
          .updateComplete
    )
  }
  await set('2026-10-15')
  expect(await state()).toMatchObject({ valid: false, under: true })
  await set('2027-01-02')
  expect(await state()).toMatchObject({ valid: false, over: true })
  await set('2026-11-28')
  expect(await state()).toMatchObject({ valid: true })
})

test('typed digits set the value and raise input and change; reset puts the first value back', async ({
  page
}) => {
  await build(page, { value: '2026-11-28' })
  await field(page).focus()
  // the page's locale is en-GB (the config): day, month, year
  await page.keyboard.type('01122027')
  await expect
    .poll(() => page.evaluate(() => (document.getElementById('d') as HTMLInputElement).value))
    .toBe('2027-12-01')
  expect(await data(page)).toEqual([['due', '2027-12-01']])
  const before = await page.evaluate(() => (window as unknown as { log: string[] }).log)
  expect(before.some((e) => e.startsWith('input:'))).toBe(true)
  // the browser commits a date when it is complete, as the chooser does when a day is picked
  expect(before.at(-1)).toBe('change:2027-12-01')
  await page.evaluate(() => (document.getElementById('f') as HTMLFormElement).reset())
  expect(await page.evaluate(() => (document.getElementById('d') as HTMLInputElement).value)).toBe(
    '2026-11-28'
  )
})

test('disabled, by itself or by a fieldset, takes no focus and no input and is not submitted', async ({
  page
}) => {
  await build(page, { value: '2026-11-28', disabled: '' })
  expect(await data(page)).toEqual([])
  expect(
    await page.evaluate(
      () =>
        (document.getElementById('d')!.shadowRoot!.querySelector('input') as HTMLInputElement)
          .disabled
    )
  ).toBe(true)
  await page.evaluate(() => {
    const el = document.getElementById('d')!
    el.removeAttribute('disabled')
    const fieldset = document.createElement('fieldset')
    fieldset.disabled = true
    el.before(fieldset)
    fieldset.append(el)
  })
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (document.getElementById('d')!.shadowRoot!.querySelector('input') as HTMLInputElement)
            .disabled
      )
    )
    .toBe(true)
  expect(await data(page)).toEqual([])
})

test('the capsule is in the tint while the field has the focus (which the chooser keeps), and gray again when it is left', async ({
  page
}) => {
  await build(page, { value: '2026-11-28' })
  const tinted = (): Promise<string> =>
    page.evaluate(
      () =>
        getComputedStyle(document.getElementById('d')!.shadowRoot!.querySelector('.capsule')!)
          .backgroundColor
    )
  const rest = await tinted()
  await field(page).click()
  await expect.poll(tinted).not.toBe(rest)
  // the chooser, open, takes the keys: the field is left by the focus moving on
  await page.evaluate(() => (document.activeElement as HTMLElement).blur())
  await expect.poll(tinted).toBe(rest)
})
