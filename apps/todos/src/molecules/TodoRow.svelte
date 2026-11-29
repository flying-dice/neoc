<!-- @molecule TodoRow — one todo: the check that ticks it off, its title (typed over to rename it), when it is due, who completed it, its flag, and its details (notes, the day, who added it, delete) when they are open -->
<script lang="ts">
  type Todo = VosApp.Todos.Todo
  import { dueLabel, isOverdue } from '../lib/dates'
  import type { Who } from '@vos/kit/members'

  interface Props {
    todo: Todo
    /** Today, as `2026-06-09`: what the due day is read against. */
    today: string
    /** The name of the list it is in, shown where todos of several lists are together. */
    listName?: string
    /** Who added it and who completed it, as they are now; left out for nobody. */
    addedBy?: Who
    completedBy?: Who
    /** The details are open. */
    expanded?: boolean
    ontoggle: () => void
    onflag: () => void
    onexpand: () => void
    onrename: (title: string) => void
    onnotes: (notes: string) => void
    /** A day as `2026-06-09`, or empty for none. */
    ondue: (due: string) => void
    onremove: () => void
  }

  let { todo, today, listName = '', addedBy, completedBy, expanded = false, ontoggle, onflag, onexpand, onrename, onnotes, ondue, onremove }: Props =
    $props()

  const id = $derived(`todos-item-${todo.id}`)
  const due = $derived(dueLabel(todo.due, today))
  const overdue = $derived(!todo.done && isOverdue(todo.due, today))

  /** A kit field: the text it holds. */
  type Field = HTMLElement & { value: string }

  // A field commits when it is left, and on Enter (its form is submitted). A title cannot be blank: the field takes back
  // the one the todo has. Text the todo already has goes nowhere.
  function rename(field: Field): void {
    if (field.value.trim() === '') field.value = todo.title
    else if (field.value.trim() !== todo.title) onrename(field.value)
  }
  function annotate(field: Field): void {
    if (field.value !== todo.notes) onnotes(field.value)
  }
  /** Enter in a field: commit what it holds, and stay in it. */
  function entered(event: SubmitEvent, commit: (field: Field) => void): void {
    event.preventDefault()
    const field = (event.currentTarget as HTMLFormElement).querySelector<Field>('ui-text-field')
    if (field) commit(field)
  }
</script>

<ui-row class="todo" class:done={todo.done} data-testid={id}>
  <ui-check
    slot="leading"
    hit
    checked={todo.done}
    label="{todo.done ? 'Completed' : 'Complete'}: {todo.title}"
    onchange={ontoggle}
    data-testid="{id}-check"
  ></ui-check>
  <div class="text" class:about-below={Boolean(listName || due || todo.flagged || (todo.done && completedBy) || (todo.notes && !expanded))}>
    <form onsubmit={(e) => entered(e, rename)}>
      <ui-text-field
        variant="bare"
        label="Title"
        autocomplete="off"
        enterkeyhint="done"
        maxlength={500}
        value={todo.title}
        onchange={(e) => rename(e.currentTarget as Field)}
        data-testid="{id}-title"
      ></ui-text-field>
    </form>
    {#if listName || due || todo.flagged || (todo.done && completedBy) || (todo.notes && !expanded)}
      <p class="about">
        {#if listName}<span data-testid="{id}-list">{listName}</span>{/if}
        {#if todo.flagged}<span class="flagged" data-testid="{id}-flagged-label"><ui-icon name="flag" size="12"></ui-icon>Flagged</span>{/if}
        {#if due}<span class:overdue data-testid="{id}-due-label">{due}</span>{/if}
        {#if todo.done && completedBy}<span class="by" data-testid="{id}-completed-by">Completed by <ui-member name={completedBy.name} avatar={completedBy.avatar} agent={completedBy.agent} state={completedBy.state} size={16}></ui-member></span>{/if}
        {#if todo.notes && !expanded}<span class="notes" data-testid="{id}-notes-label">{todo.notes}</span>{/if}
      </p>
    {/if}
  </div>
  <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <ui-button
    slot="trailing"
    variant={expanded ? 'tinted' : 'plain'}
    square
    toggle
    pressed={expanded}
    hit
    label="Details: {todo.title}"
    title="Details"
    onclick={onexpand}
    data-testid="{id}-details"
  >
    <ui-icon slot="icon" name="info.circle"></ui-icon>
  </ui-button>
</ui-row>
{#if expanded}
  <ui-row data-testid="{id}-notes-row">
    <span slot="leading" class="gutter" aria-hidden="true"></span>
    <span class="key">Notes</span>
    <form class="field" onsubmit={(e) => entered(e, annotate)}>
      <ui-text-field
        variant="bare"
        label="Notes"
        placeholder="Optional"
        autocomplete="off"
        enterkeyhint="done"
        maxlength={2000}
        value={todo.notes}
        onchange={(e) => annotate(e.currentTarget as Field)}
        data-testid="{id}-notes"
      ></ui-text-field>
    </form>
  </ui-row>
  <ui-row data-testid="{id}-due-row">
    <span slot="leading" class="gutter" aria-hidden="true"></span>
    <span class="key">Due</span>
    <ui-date-field
      variant="bare"
      label="Due"
      value={todo.due}
      onchange={(e) => ondue((e.currentTarget as unknown as Field).value)}
      data-testid="{id}-due"
    ></ui-date-field>
  </ui-row>
  {#if todo.due}
    <ui-row heading="Clear Date" tappable action onpress={() => ondue('')} data-testid="{id}-no-due">
      <span slot="leading" class="gutter" aria-hidden="true"></span>
    </ui-row>
  {/if}
  <!-- no space between the two: a text node in the row's slot would take the place of its heading -->
  <ui-row heading="Flagged"
    ><span slot="leading" class="gutter" aria-hidden="true"></span><ui-toggle
      slot="trailing"
      label="Flagged: {todo.title}"
      checked={todo.flagged}
      onchange={onflag}
      data-testid="{id}-flag"
    ></ui-toggle></ui-row
  >
  {#if addedBy}
    <ui-row data-testid="{id}-added-by-row">
      <span slot="leading" class="gutter" aria-hidden="true"></span>
      <span class="added" data-testid="{id}-added-by">Added by <ui-member name={addedBy.name} avatar={addedBy.avatar} agent={addedBy.agent} state={addedBy.state} size={16}></ui-member></span>
    </ui-row>
  {/if}
  <ui-row heading="Delete Todo" tappable destructive onpress={onremove} data-testid="{id}-remove">
    <span slot="leading" class="gutter" aria-hidden="true"></span>
  </ui-row>
{/if}

<style>
  .done ui-text-field[variant='bare']::part(input) {
    color: var(--label-secondary);
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  /* the field is 44 high around one line of text: the line sits on the row's padding. Under it, the line of what the todo
     is about starts below the field's box, so that no text lies over a control's hit area (TYPE-28) */
  .text ui-text-field {
    margin-block: -11px;
  }
  .about-below ui-text-field {
    margin-bottom: 0;
  }
  .about {
    display: flex;
    gap: 8px;
    margin: 0;
    font: var(--type-footnote);
    letter-spacing: var(--tracking-footnote);
    color: var(--label-secondary);
    white-space: nowrap;
  }
  .about span {
    flex: none;
  }
  .about .flagged {
    display: inline-flex;
    align-items: center;
    gap: 2px;
  }
  /* overdue is said by weight and the strongest ink, not by red: red is for errors and for destroying (COLOR-08) */
  .about .overdue {
    font-weight: 600;
    color: var(--label);
  }
  .about .by,
  .added {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .added {
    margin: 0;
    font: var(--type-footnote);
    color: var(--label-secondary);
  }
  /* the notes take what room is left, and are cut short */
  .about .notes {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* the details sit under the title, clear of the check: the width of the check and its gap to the text */
  .gutter {
    display: block;
    width: 30px;
  }
  .key {
    flex: none;
    width: 4.5em;
  }
  .field {
    flex: 1;
    min-width: 0;
  }
  .field ui-text-field {
    margin-block: -11px;
  }
  ui-text-field {
    display: block;
  }
</style>
