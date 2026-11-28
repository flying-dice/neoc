<!-- @organism ChannelSheet — the sheet that starts a channel or renames the open one: its name (letters, digits and dashes, 1 to 80 characters, that no other channel has), what is wrong with it under the field, and Cancel and Create (or Save) in its bar -->
<script lang="ts">
  import Sheet from '../atoms/Sheet.svelte'

  interface Props {
    mode: 'new' | 'rename'
    name: string
    /** What is wrong with the name as it is typed. */
    problem: string | null
    /** The backend's word on the name that was sent (another channel has it). */
    refused: string | null
    /** There is a name, and nothing wrong with it. */
    ready: boolean
    onname: (name: string) => void
    onsave: () => void
    oncancel: () => void
  }

  let { mode, name, problem, refused, ready, onname, onsave, oncancel }: Props = $props()

  let field = $state<HTMLElement>()
  const wrong = $derived(problem ?? refused)

  // the sheet gives its field the focus as it opens: `autofocus` is refused in an app's frame
  $effect(() => {
    field?.focus()
  })
</script>

<Sheet labelledby="teams-sheet-title" testid="teams-sheet" onclose={oncancel}>
  <form
    novalidate
    onsubmit={(e) => {
      e.preventDefault()
      if (ready) onsave()
    }}
  >
    <header class="nav">
      <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <ui-button variant="plain" hit onclick={oncancel} data-testid="teams-sheet-cancel">Cancel</ui-button>
      <h2 id="teams-sheet-title">{mode === 'new' ? 'New Channel' : 'Rename Channel'}</h2>
      <ui-button variant="plain" type="submit" hit disabled={!ready} data-testid="teams-sheet-save">{mode === 'new' ? 'Create' : 'Save'}</ui-button>
    </header>
    <ui-list variant="insetGrouped" label="The channel's name">
      <ui-section
        footer={wrong ?? 'Letters, digits and dashes, like design-review.'}
        footer-tone={wrong ? 'error' : 'note'}
        data-testid="teams-sheet-form"
      >
        <ui-row>
          <span class="hash" aria-hidden="true">#</span>
          <ui-text-field
            bind:this={field}
            variant="bare"
            label="Name"
            placeholder="design-review"
            autocomplete="off"
            autocapitalize="off"
            enterkeyhint="done"
            maxlength={80}
            invalid={wrong !== null}
            value={name}
            oninput={(e) => onname((e.currentTarget as unknown as { value: string }).value)}
            data-testid="teams-sheet-name"
          ></ui-text-field>
        </ui-row>
      </ui-section>
    </ui-list>
  </form>
</Sheet>

<style>
  .nav {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    min-height: 52px;
    padding: 0 8px;
  }
  .nav > :first-child {
    justify-self: start;
  }
  .nav > :last-child {
    justify-self: end;
  }
  h2 {
    margin: 0;
    font: var(--type-headline);
  }
  form {
    padding-bottom: 12px;
  }
  .hash {
    margin-inline-end: 6px;
    font: var(--type-body);
    color: var(--label-secondary);
  }
  ui-text-field {
    flex: 1;
  }
</style>
