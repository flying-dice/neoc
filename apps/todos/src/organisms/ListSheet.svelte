<!-- @organism ListSheet — the New List form sheet: Cancel, New List, Add (there once a name is typed and free); a Name with one sentence under it saying what is wrong, and the seven colours, the next in turn chosen -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'
  import { BlockFooter, BlockTitle, Link, List, ListInput, NavLeft, NavRight, NavTitle, Navbar, Page, Popup } from 'framework7-svelte'
  import { drive } from '../lib/modals'
  import { COLORS } from '../lib/views'
  import { COLOR_NAMES, PALETTE, glyphOn } from '../lib/tiles'
  import type { ListForm, Todos } from '../lib/todos.svelte'

  interface Props {
    todos: Todos
  }

  let { todos }: Props = $props()

  let popup = $state<Popup | undefined>()
  // the form sheet is as tall as what it holds (a card, not a 630-point square)
  let fieldsHeight = $state(0)
  // set on the popup element itself, beside Framework7's own inline styles (a `style` prop would replace them)
  $effect(() => {
    const el = (popup as { instance?: () => { el?: HTMLElement } | undefined } | undefined)?.instance?.()?.el
    if (!el || fieldsHeight === 0) return
    el.style.setProperty('--f7-popup-tablet-height', `${fieldsHeight + 50}px`)
  })
  $effect(() => drive(popup, todos.listForm !== null))

  // the form stays on screen while the sheet closes
  let last = $state<ListForm | null>(null)
  $effect.pre(() => {
    if (todos.listForm) last = { ...todos.listForm }
  })
  const form = $derived(todos.listForm ?? last)
  const error = $derived(todos.listFormError)
  /** A refused add is said here too: the banner is under the sheet. */
  const footer = $derived(error ?? (todos.listForm ? todos.failure : null))

  /** Tie the footer to the name field (Framework7 renders the input): it describes it, and marks it invalid. */
  function describe(node: HTMLElement, state: { invalid: boolean; footer: boolean }): { update(state: { invalid: boolean; footer: boolean }): void } {
    const apply = ({ invalid, footer }: { invalid: boolean; footer: boolean }): void => {
      const input = node.querySelector<HTMLInputElement>('#todos-sheet-name')
      if (!input) return
      if (footer) input.setAttribute('aria-describedby', 'todos-sheet-footer')
      else input.removeAttribute('aria-describedby')
      if (invalid) input.setAttribute('aria-invalid', 'true')
      else input.removeAttribute('aria-invalid')
    }
    apply(state)
    return { update: apply }
  }

  const commit = (): void => void todos.commitList()
  /** Return adds, from the name. */
  const onkeydown = (event: KeyboardEvent): void => {
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement && event.target.type === 'text') {
      event.preventDefault()
      commit()
    }
  }
</script>

<Popup
  bind:this={popup}
  closeOnEscape={false}
  swipeToClose={false}
  class="todos-sheet todos-list-sheet"
  onPopupClosed={() => todos.listForm && todos.closeListForm()}
  data-testid="todos-sheet"
>
  {#if form}
    <Page>
      <Navbar outline={false}>
        <NavLeft>
          <Link onClick={() => todos.closeListForm()} role="button" data-testid="todos-sheet-cancel">Cancel</Link>
        </NavLeft>
        <NavTitle>New List</NavTitle>
        <NavRight>
          <Link
            class="confirm {todos.listFormCanSave ? '' : 'disabled'}"
            onClick={commit}
            role="button"
            aria-disabled={!todos.listFormCanSave}
            data-testid="todos-sheet-add">Add</Link
          >
        </NavRight>
      </Navbar>
      <div class="fields" bind:offsetHeight={fieldsHeight} {onkeydown} use:describe={{ invalid: error !== null, footer: footer !== null }} role="presentation">
        <section>
          <List inset strong>
            <ListInput
              type="text"
              inputId="todos-sheet-name"
              placeholder="Groceries"
              value={form.name}
              autocapitalize="words"
              onInput={(event: Event) => {
                if (todos.listForm) todos.listForm.name = (event.target as HTMLInputElement).value
              }}
              data-testid="todos-sheet-name"
            >
              <label slot="label" for="todos-sheet-name">Name</label>
            </ListInput>
          </List>
          {#if footer}
            <BlockFooter id="todos-sheet-footer" class="error" data-testid="todos-sheet-footer">{footer}</BlockFooter>
          {/if}
        </section>
        <section aria-labelledby="todos-colour-header">
          <BlockTitle id="todos-colour-header">Colour</BlockTitle>
          <div class="swatches" role="radiogroup" aria-labelledby="todos-colour-header">
            {#each COLORS as color (color)}
              {@const [light, dark] = PALETTE[color]}
              <label class="swatch" class:chosen={form.color === color} style:--sw-light={light} style:--sw-dark={dark} style:--ck-light={glyphOn(light)} style:--ck-dark={glyphOn(dark)}>
                <input
                  type="radio"
                  name="todos-colour"
                  value={color}
                  checked={form.color === color}
                  aria-label={COLOR_NAMES[color]}
                  onchange={() => {
                    if (todos.listForm) todos.listForm.color = color
                  }}
                  data-testid="todos-colour-{color}"
                />
                <span class="dot"><span class="check"><Glyph name="checkmark_alt" size={15} /></span></span>
              </label>
            {/each}
          </div>
        </section>
      </div>
    </Page>
  {/if}
</Popup>

<style>
  .fields {
    padding: 8px 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .fields :global(.list) {
    margin: 0;
    --f7-list-inset-side-margin: 0px;
    --f7-label-width: 96px;
    --f7-list-item-padding-vertical: 0px;
    --f7-input-height: 44px;
  }
  /* the name's label in a column of its own, beside the field (an inline label) */
  .fields :global(.item-input .item-inner) {
    flex-direction: row;
    align-items: center;
  }
  .fields :global(.item-input .item-label) {
    flex: none;
    width: 96px;
    margin: 0;
    font-size: 17px;
    color: var(--todos-label);
  }
  .fields :global(.item-input .item-input-wrap) {
    flex: 1;
    min-width: 0;
    margin: 0;
  }
  .fields :global(input[aria-invalid='true']) {
    color: var(--todos-red);
  }
  .fields :global(.block-title) {
    margin: 0 16px 8px;
    font-size: 13px;
    line-height: 16px;
    font-weight: 400;
    text-transform: uppercase;
    color: var(--todos-label2);
  }
  .fields :global(.block-footer) {
    margin: 8px 0 0;
    font-size: 13px;
    line-height: 18px;
    overflow-wrap: anywhere;
  }
  .fields :global(.block-footer.error) {
    color: var(--todos-red);
  }
  .swatches {
    display: flex;
    background: var(--todos-row);
    border-radius: 10px;
  }
  .swatch {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .swatch input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    cursor: pointer;
  }
  .swatch:focus-within {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -2px;
    border-radius: 10px;
  }
  .dot {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--sw-light);
    color: var(--ck-light);
  }
  :global(html.dark) .dot {
    background: var(--sw-dark);
    color: var(--ck-dark);
  }
  .chosen .dot {
    box-shadow:
      0 0 0 2px var(--todos-row),
      0 0 0 4px var(--todos-label);
  }
  .check {
    display: none;
  }
  .chosen .check {
    display: inline-flex;
  }
  /* a form sheet: 540 wide, as tall as its fields (set beside), corners of 14, on the grouped background */
  :global(.todos-app .todos-list-sheet) {
    --f7-popup-tablet-width: 540px;
    --f7-popup-tablet-border-radius: 14px;
  }
  :global(.todos-app .todos-sheet .confirm) {
    font-weight: 600;
  }
  :global(.todos-app .todos-sheet .confirm.disabled) {
    opacity: 1;
    color: var(--todos-label3);
  }
</style>
