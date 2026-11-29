import { css, html, type TemplateResult } from 'lit'
import { ifDefined } from 'lit/directives/if-defined.js'
import { live } from 'lit/directives/live.js'
import { define } from '../define'
import { FormControl, type ValidityResult } from '../form-control'
import { base } from '../styles'

const ISO = /^(\d{4})-(\d{2})-(\d{2})$/

/** The calendar date an ISO string names, or null when it names none (`2026-02-30` is none). */
function parse(iso: string | undefined): Date | null {
  const m = ISO.exec(iso ?? '')
  if (!m) return null
  const [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])]
  // a local date, so that the day shown is the day written in any time zone
  const date = new Date(2000, 0, 1)
  // setFullYear, not the constructor: that reads a year under 100 as 19xx, and a year being typed is 0002 for a moment
  date.setFullYear(y, mo - 1, d)
  return date.getFullYear() === y && date.getMonth() === mo - 1 && date.getDate() === d
    ? date
    : null
}

/**
 * A date (the compact date picker of iPadOS): the day in a gray capsule, in the tint while the system's date chooser
 * is open (while the field has the focus, which the chooser keeps). Tapping it opens that chooser; with the keyboard, the day, month and year can be typed. A form control (see
 * `FormControl`): with a `name` it submits its value, an ISO date (`2026-11-28`), or nothing while it is empty; and
 * `required`, `min` and `max` take part in validation (`checkValidity`, `validity`, ...).
 *
 * The value is always an ISO date, whatever the person's locale shows in the capsule. There is no clear button, as the
 * compact picker has none: an app that lets the date be removed offers its own action, and sets `value` to `''`.
 *
 * The capsule is drawn 34 pt high inside a 44 pt high hit area. In a `ui-row` give it `variant="bare"`: it takes the
 * rest of the row's width after the label, and its capsule starts where a `ui-text-field`'s text would.
 *
 * @tag ui-date-field
 * @fires {InputEvent} input - The person picked or typed a date. `value` is already updated (the native event, passed through).
 * @fires {Event} change - The person committed a date (picked it, or typed one to its end). It has no `detail`: read `value`.
 * @csspart input - The inner date input, which takes the clicks and the keys.
 * @csspart capsule - The gray capsule that shows the date.
 */
export class UiDateField extends FormControl {
  static properties = {
    /** The date, as an ISO date (`2026-11-28`); `''` for none. */
    value: { type: String },
    /** The earliest date that can be chosen, as an ISO date. */
    min: { type: String },
    /** The latest date that can be chosen, as an ISO date. */
    max: { type: String },
    /** The words shown while there is no date (default `No Date`). */
    placeholder: { type: String },
    /** The form is invalid while there is no date. */
    required: { type: Boolean, reflect: true },
    /** `field` (default): a capsule at its own width. `bare`: for use inside a `ui-row`, filling the rest of its width. */
    variant: { type: String, reflect: true }
  }
  declare value: string
  declare min: string | undefined
  declare max: string | undefined
  declare placeholder: string
  declare required: boolean
  declare variant: 'field' | 'bare'
  private initial = ''

  static styles = [
    base,
    css`
      :host {
        display: inline-block;
        vertical-align: middle;
        min-width: 0;
      }
      /* 44 pt high, always: the strip around the 34 pt capsule is layout space the field owns (a click on it opens the chooser) */
      :host {
        --ui-hit: 44px;
        height: fit-content;
      }
      :host([variant='bare']) {
        display: block;
        flex: 1;
      }
      .box {
        display: flex;
        align-items: center;
        min-height: var(--ui-hit, 0px);
      }
      .capsule {
        position: relative;
        display: inline-flex;
        align-items: center;
        max-width: 100%;
        min-height: 34px;
        padding: 0 12px;
        border-radius: var(--radius-sm);
        background: var(--fill-tertiary);
        font: var(--type-body);
        letter-spacing: var(--tracking-body);
        color: var(--label);
        white-space: nowrap;
        transition:
          background-color var(--duration-fast) ease,
          color var(--duration-fast) ease;
      }
      .text {
        overflow: hidden;
        text-overflow: ellipsis;
        font-variant-numeric: tabular-nums;
      }
      .empty .text {
        color: var(--placeholder);
      }
      /* while the field has the focus (which the chooser keeps while it is open: the browser gives the page no event for
         the chooser) the capsule is in the tint, as the compact picker's is */
      :host(:focus-within) .capsule {
        background: color-mix(in srgb, var(--tint) 15%, transparent);
        color: light-dark(
          color-mix(in oklab, var(--tint) 78%, black),
          color-mix(in oklab, var(--tint) 78%, white)
        );
      }
      /* The native date input is the control: it covers the capsule and the strip around it, and is not seen. Its own
         calendar button is stretched over all of it, so a click anywhere opens the chooser, with no script (a page in a
         sandboxed frame may not call showPicker). Its segments still take typed digits. */
      input {
        position: absolute;
        inset: -5px 0;
        width: 100%;
        height: calc(100% + 10px);
        margin: 0;
        padding: 0;
        border: 0;
        opacity: 0;
        background: transparent;
        color: transparent;
        cursor: pointer;
        font: inherit;
        color-scheme: inherit;
      }
      input::-webkit-calendar-picker-indicator {
        position: absolute;
        inset: 0;
        width: 100%;
        height: 100%;
        margin: 0;
        padding: 0;
        opacity: 0;
        cursor: pointer;
      }
      .capsule:has(input:focus-visible) {
        outline: 3px solid var(--focus-ring);
        outline-offset: 2px;
      }
      .capsule:has(input:disabled) {
        opacity: 0.4;
      }
      input:disabled {
        cursor: default;
      }
    `
  ]

  constructor() {
    super()
    this.value = ''
    this.placeholder = 'No Date'
    this.required = false
    this.variant = 'field'
  }

  private get input(): HTMLInputElement | null {
    return this.renderRoot.querySelector('input')
  }

  protected get formValue(): string | null {
    return parse(this.value) ? this.value : null
  }

  protected captureInitial(): void {
    this.initial = this.value
  }

  protected resetValue(): void {
    this.value = this.initial
  }

  protected restoreValue(state: string | File | FormData | null): void {
    if (typeof state === 'string') this.value = state
  }

  /** The inner input does the checking (required, range, a half-typed date); the field reports what it finds. */
  protected computeValidity(): ValidityResult {
    const input = this.input
    if (!input || input.validity.valid) return { flags: {}, message: '' }
    const v = input.validity
    return {
      flags: {
        valueMissing: v.valueMissing,
        rangeUnderflow: v.rangeUnderflow,
        rangeOverflow: v.rangeOverflow,
        badInput: v.badInput
      },
      message: input.validationMessage
    }
  }

  private onInput = (e: Event): void => {
    this.value = (e.target as HTMLInputElement).value
  }

  private onChange = (): void => {
    // the native `change` does not cross the shadow boundary
    this.dispatchEvent(new Event('change', { bubbles: true, composed: true }))
  }

  render(): TemplateResult {
    const date = parse(this.value)
    const text = date
      ? new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' }).format(date)
      : this.placeholder
    return html`<div class="box">
      <!-- aria-disabled: the text is a sibling of the disabled input, and axe exempts a disabled control's text from contrast only where it sees the control disabled around it -->
      <span
        class="capsule ${date ? '' : 'empty'}"
        part="capsule"
        aria-disabled=${ifDefined(this.isDisabled ? 'true' : undefined)}
      >
        <span class="text" aria-hidden="true">${text}</span>
        <input
          part="input"
          type="date"
          .value=${live(date ? this.value : '')}
          min=${ifDefined(parse(this.min) ? this.min : undefined)}
          max=${ifDefined(parse(this.max) ? this.max : undefined)}
          aria-label=${ifDefined(this.accessibleName)}
          aria-description=${ifDefined(this.description || undefined)}
          ?disabled=${this.isDisabled}
          ?required=${this.required}
          @input=${this.onInput}
          @change=${this.onChange}
        />
      </span>
    </div>`
  }
}

define('ui-date-field', UiDateField)
declare global {
  interface HTMLElementTagNameMap {
    'ui-date-field': UiDateField
  }
}
