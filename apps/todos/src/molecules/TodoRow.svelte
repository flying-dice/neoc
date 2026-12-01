<!-- @molecule TodoRow — one todo in a list: a 44-point checkbox, then the title, a line with its list, Flagged and its day (red and semibold when overdue), and a line of notes; the open one a full-width tint row -->
<script lang="ts">
  import Glyph from '../atoms/Glyph.svelte'

  interface Props {
    todo: VosApp.Todos.Todo
    /** The name of its list, shown in a smart list (empty in a list of the person's own). */
    listName: string
    /** How its day reads (Today, 27 Nov 2026), empty for none. */
    day: string
    overdue: boolean
    /** The open todo, highlighted (never on a stack, where the row leads on with a chevron). */
    selected: boolean
    compact: boolean
    ontoggle: () => void
    onopen: () => void
  }

  let { todo, listName, day, overdue, selected, compact, ontoggle, onopen }: Props = $props()

  const flagged = $derived(todo.flagged && !todo.done)
  const hasMeta = $derived(listName !== '' || flagged || day !== '')
</script>

<li class="todo" class:selected class:done={todo.done} data-testid="todos-row-{todo.id}">
  <div class="item-content">
    <label class="check checkbox">
      <input
        type="checkbox"
        checked={todo.done}
        onchange={(event) => {
          // the board answers with the new state: until then the box shows what it was
          ;(event.currentTarget as HTMLInputElement).checked = todo.done
          ontoggle()
        }}
        aria-label={todo.done ? `Mark ${todo.title} not done` : `Mark ${todo.title} done`}
        data-testid="todos-check-{todo.id}"
      />
      <i class="icon-checkbox" aria-hidden="true"></i>
    </label>
    <button type="button" class="item-inner open" aria-current={selected ? 'true' : undefined} onclick={onopen} data-testid="todos-open-{todo.id}">
      <span class="text">
        <span class="title">{todo.title}</span>
        {#if hasMeta}
          <span class="meta">
            {#if listName !== ''}<span class="list-name">{listName}</span>{/if}
            {#if flagged}{#if listName !== ''}<span class="dot" aria-hidden="true">·</span>{/if}<span class="whole">Flagged</span>{/if}
            {#if day !== ''}{#if listName !== '' || flagged}<span class="dot" aria-hidden="true">·</span>{/if}<span class="whole" class:overdue
                >{day}{#if overdue}<span class="sr">, overdue</span>{/if}</span
              >{/if}
          </span>
        {/if}
        {#if todo.notes !== ''}<span class="notes">{todo.notes}</span>{/if}
      </span>
      {#if compact}<span class="chevron"><Glyph name="chevron_right" size={14} /></span>{/if}
    </button>
  </div>
</li>

<style>
  .todo {
    --f7-checkbox-size: 24px;
    --f7-checkbox-border-width: 1.5px;
    --f7-checkbox-inactive-color: var(--todos-label2);
    --f7-checkbox-active-color: var(--todos-selection);
    --f7-checkbox-icon-color: #fff;
  }
  .todo.selected {
    background: var(--todos-selection);
    --f7-checkbox-inactive-color: #fff;
    --f7-checkbox-active-color: #fff;
    --f7-checkbox-icon-color: var(--todos-selection);
  }
  .item-content {
    padding-left: 4px;
    align-items: flex-start;
  }
  /* the checkbox: its own 44-point target, apart from the row's; the native box stays reachable from the keyboard */
  .check {
    flex: none;
    width: 44px;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .check input[type='checkbox'] {
    display: block;
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
    opacity: 0;
    z-index: 1;
    cursor: pointer;
  }
  .check:focus-within {
    outline: 2px solid var(--f7-theme-color);
    outline-offset: -4px;
    border-radius: 50%;
  }
  .selected .check:focus-within,
  .selected .open:focus-visible {
    outline-color: #fff;
  }
  .open {
    flex: 1;
    min-width: 0;
    border: 0;
    margin: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
    align-items: flex-start;
    padding: 10.5px 16px 10.5px 0;
    gap: 8px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .title {
    font-size: 17px;
    line-height: 20px;
    color: var(--todos-label);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .done .title {
    color: var(--todos-label2);
  }
  .meta {
    display: flex;
    gap: 4px;
    min-width: 0;
    font-size: 15px;
    line-height: 18px;
    color: var(--todos-label2);
    white-space: nowrap;
  }
  /* a long line gives way in the list name only; Flagged and the day always show whole */
  .list-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .whole {
    flex: none;
  }
  .overdue {
    color: var(--todos-red);
    font-weight: 600;
  }
  .notes {
    font-size: 15px;
    line-height: 19px;
    color: var(--todos-label2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .selected :is(.title, .meta, .notes, .overdue) {
    color: #fff;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .chevron {
    flex: none;
    padding-top: 4px;
    color: var(--todos-label3);
  }
</style>
