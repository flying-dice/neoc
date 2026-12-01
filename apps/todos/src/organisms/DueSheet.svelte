<!-- @organism DueSheet — the form sheet a todo's day is picked in: Cancel, Due, Save; Today, Tomorrow and Next Week, Framework7's calendar for a month of days (Monday first), and Clear Date. Save keeps the chosen day, Cancel nothing -->
<script lang="ts">
  import { Button, f7, Link, List, NavLeft, NavRight, NavTitle, Navbar, Page, Popup } from 'framework7-svelte'
  import { dayOf, dueLabel, shift } from '../lib/dates'
  import { drive } from '../lib/modals'
  import type { Todos } from '../lib/todos.svelte'

  interface Props {
    todos: Todos
  }

  let { todos }: Props = $props()

  let popup = $state<Popup | undefined>()
  let fieldsHeight = $state(0)
  $effect(() => {
    const el = (popup as { instance?: () => { el?: HTMLElement } | undefined } | undefined)?.instance?.()?.el
    if (!el || fieldsHeight === 0) return
    el.style.setProperty('--f7-popup-tablet-height', `${fieldsHeight + 50}px`)
  })
  $effect(() => drive(popup, todos.dueDraft !== null))

  const value = $derived(todos.dueDraft?.value ?? '')
  const quick = $derived([
    { label: 'Today', day: todos.today, testid: 'todos-due-today' },
    { label: 'Tomorrow', day: shift(todos.today, 1), testid: 'todos-due-tomorrow' },
    { label: 'Next Week', day: shift(todos.today, 7), testid: 'todos-due-next-week' }
  ])

  const dateOf = (day: string): Date => {
    const [y, m, d] = day.split('-').map(Number)
    return new Date(y ?? 1970, (m ?? 1) - 1, d ?? 1)
  }
  const choose = (day: string): void => {
    if (todos.dueDraft) todos.dueDraft.value = day
  }

  /** The calendar, made when the sheet has opened and let go when it closes. */
  interface CalendarLike {
    value: Date[] | undefined
    setValue(value: Date[]): void
    setYearMonth(year: number, month: number, duration?: number): void
    destroy(): void
  }
  let calendarEl = $state<HTMLElement | undefined>()
  let calendar: CalendarLike | undefined
  let observer: MutationObserver | undefined

  /** Framework7's days and arrows are divs and bare links: each day told and reachable as a button. */
  function decorate(root: HTMLElement): void {
    for (const day of root.querySelectorAll<HTMLElement>('.calendar-day')) {
      const outside = day.classList.contains('calendar-day-prev') || day.classList.contains('calendar-day-next') || !day.closest('.calendar-month-current')
      const y = Number(day.dataset.year)
      const m = Number(day.dataset.month)
      const d = Number(day.dataset.day)
      const text = dayOf(new Date(y, m, d))
      const want = {
        role: outside ? null : 'button',
        tabindex: outside ? '-1' : '0',
        'aria-hidden': outside ? 'true' : null,
        'aria-label': outside ? null : `${new Date(y, m, d).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })}${text === todos.today ? ', today' : ''}`,
        'aria-pressed': outside ? null : String(day.classList.contains('calendar-day-selected'))
      }
      for (const [name, v] of Object.entries(want)) {
        if (v === null) {
          if (day.hasAttribute(name)) day.removeAttribute(name)
        } else if (day.getAttribute(name) !== v) day.setAttribute(name, v)
      }
    }
    const arrows: [string, string][] = [
      ['.calendar-month-selector .calendar-prev-month-button', 'Previous month'],
      ['.calendar-month-selector .calendar-next-month-button', 'Next month'],
      ['.calendar-year-selector .calendar-prev-year-button', 'Previous year'],
      ['.calendar-year-selector .calendar-next-year-button', 'Next year']
    ]
    for (const [selector, label] of arrows) {
      const el = root.querySelector<HTMLElement>(selector)
      if (!el || el.getAttribute('aria-label') === label) continue
      el.setAttribute('role', 'button')
      el.setAttribute('tabindex', '0')
      el.setAttribute('aria-label', label)
    }
    for (const el of root.querySelectorAll<HTMLElement>('.current-month-value, .current-year-value')) {
      if (el.getAttribute('aria-live') !== 'polite') el.setAttribute('aria-live', 'polite')
    }
  }

  function open(): void {
    if (!calendarEl || calendar || !todos.dueDraft) return
    const start = todos.dueDraft.value
    calendar = f7.calendar.create({
      containerEl: calendarEl,
      value: start ? [dateOf(start)] : [],
      firstDay: 1,
      locale: 'en-GB',
      // the week's days as single letters (M T W …), Sunday first as Framework7 takes them
      dayNamesShort: Array.from({ length: 7 }, (_, i) => new Date(2026, 10, 29 + i).toLocaleDateString('en-GB', { weekday: 'narrow' })),
      monthPicker: false,
      yearPicker: false,
      touchMove: true,
      on: {
        change: (_cal: unknown, picked: unknown) => {
          const first = Array.isArray(picked) ? (picked[0] as unknown) : undefined
          const day = first instanceof Date ? dayOf(first) : ''
          if (day !== '' && day !== value) choose(day)
        }
      }
    }) as unknown as CalendarLike
    decorate(calendarEl)
    observer = new MutationObserver(() => calendarEl && decorate(calendarEl))
    observer.observe(calendarEl, { subtree: true, childList: true, attributes: true, attributeFilter: ['class'] })
  }
  function close(): void {
    observer?.disconnect()
    observer = undefined
    calendar?.destroy()
    calendar = undefined
    if (calendarEl) calendarEl.innerHTML = ''
  }
  $effect(() => close)

  // a quick day or Clear Date moves the calendar to match
  $effect(() => {
    const day = value
    if (!calendar) return
    const shown = calendar.value?.[0] ? dayOf(calendar.value[0]) : ''
    if (shown === day) return
    if (day === '') calendar.setValue([])
    else {
      const date = dateOf(day)
      calendar.setValue([date])
      calendar.setYearMonth(date.getFullYear(), date.getMonth(), 0)
    }
  })

  /** Enter or Space on a day picks it; Return elsewhere saves. */
  const onkeydown = (event: KeyboardEvent): void => {
    const target = event.target as HTMLElement
    if ((event.key === 'Enter' || event.key === ' ') && target.matches('.calendar-day, .calendar-prev-month-button, .calendar-next-month-button, .calendar-prev-year-button, .calendar-next-year-button')) {
      event.preventDefault()
      target.click()
    }
  }
</script>

<Popup
  bind:this={popup}
  closeOnEscape={false}
  swipeToClose={false}
  class="todos-sheet todos-due-sheet"
  onPopupOpened={open}
  onPopupClosed={() => {
    close()
    if (todos.dueDraft) todos.cancelDue()
  }}
  data-testid="todos-due"
>
  <Page>
    <Navbar outline={false}>
      <NavLeft>
        <Link onClick={() => todos.cancelDue()} role="button" data-testid="todos-due-cancel">Cancel</Link>
      </NavLeft>
      <NavTitle>Due</NavTitle>
      <NavRight>
        <Link class="confirm" onClick={() => void todos.saveDue()} role="button" data-testid="todos-due-save">Save</Link>
      </NavRight>
    </Navbar>
    <div class="fields" bind:offsetHeight={fieldsHeight} {onkeydown} role="presentation">
      <div class="quick" role="group" aria-label="Quick days">
        {#each quick as q (q.testid)}
          <Button
            type="button"
            class="day {value === q.day ? 'chosen' : ''}"
            aria-pressed={value === q.day}
            aria-label="{q.label}, {dueLabel(q.day, '', 'en-GB')}"
            onClick={() => choose(q.day)}
            data-testid={q.testid}>{q.label}</Button
          >
        {/each}
      </div>
      <div class="month" bind:this={calendarEl} data-testid="todos-due-calendar"></div>
      <List inset strong class="clear">
        <li>
          <button
            type="button"
            class="list-button color-red"
            class:off={value === ''}
            aria-disabled={value === ''}
            onclick={() => choose('')}
            data-testid="todos-due-clear">Clear Date</button
          >
        </li>
      </List>
    </div>
  </Page>
</Popup>

<style>
  .fields {
    padding: 8px 16px 16px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .quick {
    display: flex;
    gap: 8px;
  }
  .quick :global(.day) {
    flex: 1;
    min-width: 0;
    height: 44px;
    border-radius: 10px;
    background: var(--todos-fill3);
    color: var(--todos-label);
    font-size: 15px;
    font-weight: 400;
    text-transform: none;
  }
  .quick :global(.day.chosen) {
    background: var(--todos-selection);
    color: #fff;
  }
  /* Framework7's calendar on its own card, the month name as a Headline */
  .month {
    --f7-calendar-height: 330px;
    --f7-calendar-header-bg-color: transparent;
    --f7-calendar-week-header-bg-color: transparent;
    --f7-calendar-week-header-text-color: var(--todos-label2);
    --f7-calendar-week-header-font-size: 13px;
    --f7-calendar-week-header-height: 22px;
    --f7-calendar-day-text-color: var(--todos-label);
    --f7-calendar-day-font-size: 17px;
    --f7-calendar-day-size: 40px;
    --f7-calendar-today-bg-color: transparent;
    --f7-calendar-today-text-color: var(--f7-theme-color);
    --f7-calendar-selected-bg-color: var(--todos-selection);
    --f7-calendar-selected-text-color: #fff;
    --f7-calendar-prev-next-text-color: var(--todos-label3);
    --f7-bars-bg-color: transparent;
    --f7-bars-text-color: var(--todos-label);
    background: var(--todos-row);
    border-radius: 10px;
    overflow: hidden;
    padding-bottom: 8px;
  }
  .month :global(.calendar) {
    background: transparent;
  }
  /* the calendar's own month bar sits in the card (in a page, Framework7 would pin a top toolbar under the navbar) */
  .month :global(.toolbar) {
    position: relative;
    top: auto;
    flex: none;
  }
  .month :global(.calendar-day:focus-visible) {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -4px;
    border-radius: 50%;
  }
  .fields :global(.list) {
    margin: 0;
    --f7-list-inset-side-margin: 0px;
  }
  /* Framework7's list button as a real button: reachable and pressable from the keyboard */
  .fields :global(.list-button) {
    display: block;
    width: 100%;
    border: 0;
    margin: 0;
    background: none;
    font: inherit;
    font-size: 17px;
    line-height: var(--f7-list-item-min-height);
    cursor: pointer;
  }
  .fields .list-button.off {
    cursor: default;
    opacity: 1;
    color: var(--todos-label3);
  }
  :global(.todos-app .todos-due-sheet) {
    --f7-popup-tablet-width: 420px;
    --f7-popup-tablet-border-radius: 14px;
  }
</style>
