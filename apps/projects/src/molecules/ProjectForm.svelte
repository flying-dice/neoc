<!-- @molecule ProjectForm — a new project as it is typed, as a sheet of iPadOS is: Cancel, New Project and Add in its bar, then a row each for its name and the key its issues are numbered under, and what is wrong with them in the footer under the rows; Add cannot be pressed until there is something right to add, Escape is Cancel, and the name has the focus when it opens -->
<script lang="ts">
  import { onMount } from 'svelte'
  import type { Problems, ProjectDraft } from '../lib/projects.svelte'

  interface Props {
    /** What is typed so far. */
    draft: ProjectDraft
    /** What is wrong with each field as it is typed. */
    problems: Problems<'name' | 'key'>
    /** There is a name and a key, and nothing wrong with either. */
    ready: boolean
    /** The backend's word on the project that was sent and not added (another project has the key). */
    refused?: string | null
    /** A call is in flight: nothing more is added until it is answered. */
    busy?: boolean
    ondraft: (change: Partial<ProjectDraft>) => void
    onadd: () => void
    /** Cancel, or Escape: the page leaves the form, or asks first when something was typed. */
    oncancel: () => void
  }

  let { draft, problems, ready, refused = null, busy = false, ondraft, onadd, oncancel }: Props = $props()

  const valueOf = (e: Event): string => (e.currentTarget as unknown as { value: string }).value

  // A field says what is wrong with it once the person has left it, not while they are still typing; from then on it
  // follows what is typed.
  let left = $state({ name: false, key: false })
  const nameProblem = $derived(left.name ? problems.name : null)
  const keyProblem = $derived(left.key ? problems.key : null)
  // one footer for the rows: the first thing that is wrong, top to bottom, then what the backend refused
  const problem = $derived(nameProblem ?? keyProblem ?? refused)
  const example = $derived(draft.key.trim() === '' ? 'WEB' : draft.key.trim())

  // the focus goes into the form when it opens: to its first field, once the kit has drawn it
  let name = $state<(HTMLElement & { updateComplete: Promise<unknown> }) | undefined>()
  onMount(async () => {
    await name?.updateComplete
    name?.shadowRoot?.querySelector('input')?.focus()
  })
</script>

<!-- Escape is Cancel while the focus is in the form (a modal's own Escape, the sheet's, is not in it) -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<form
  class="project"
  novalidate
  aria-label="New Project"
  data-testid="projects-starting"
  onkeydown={(e) => {
    if (e.key === 'Escape' && !e.isComposing && !e.defaultPrevented) {
      e.preventDefault()
      oncancel()
    }
  }}
  onsubmit={(e) => {
    e.preventDefault()
    // Return in a field: what is wrong is said now
    left = { name: true, key: true }
    if (ready && !busy) onadd()
  }}
>
  <header class="bar">
    <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <ui-button id="projects-form-cancel" variant="plain" bar hit onclick={oncancel} data-testid="projects-form-cancel">Cancel</ui-button>
    <h1>New Project</h1>
    <span class="end">
      {#if busy}<ui-spinner label="Adding the project" data-testid="projects-form-busy"></ui-spinner>{/if}
      <ui-button type="submit" variant="plain" bar confirm hit disabled={!ready || busy} data-testid="projects-form-add">Add</ui-button>
    </span>
  </header>
  <div class="fields">
    <ui-list variant="insetGrouped" label="A new project">
      <ui-section
        footer={problem ?? `Its issues are numbered under the key: ${example}-1, ${example}-2.`}
        footer-tone={problem ? 'error' : 'note'}
        data-testid="projects-form"
      >
        <ui-row>
          <span class="field">Name</span>
          <ui-text-field
            variant="bare"
            label="Name"
            description={nameProblem ?? undefined}
            placeholder="Website"
            autocomplete="off"
            autocapitalize="words"
            enterkeyhint="next"
            maxlength={60}
            invalid={nameProblem !== null}
            bind:this={name}
            value={draft.name}
            oninput={(e) => ondraft({ name: valueOf(e) })}
            onfocusout={() => (left.name = true)}
            data-testid="projects-form-name"
          ></ui-text-field>
        </ui-row>
        <ui-row>
          <span class="field">Key</span>
          <ui-text-field
            variant="bare"
            label="Key"
            description={(keyProblem ?? refused) || undefined}
            placeholder="WEB"
            autocomplete="off"
            autocapitalize="off"
            enterkeyhint="done"
            maxlength={5}
            invalid={keyProblem !== null || (nameProblem === null && refused !== null)}
            value={draft.key}
            oninput={(e) => ondraft({ key: valueOf(e) })}
            onfocusout={() => (left.key = true)}
            data-testid="projects-form-key"
          ></ui-text-field>
        </ui-row>
      </ui-section>
    </ui-list>
  </div>
</form>

<style>
  .project {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    /* a bar item draws 4px inside its box: 12 + 4 keeps its text 16 from the edge */
    padding: 0 12px 8px;
    border-bottom: 1px solid var(--separator);
  }
  .bar > ui-button:first-child {
    justify-self: start;
  }
  .end {
    justify-self: end;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h1 {
    margin: 0;
    min-width: 0;
    font: var(--type-headline);
    letter-spacing: var(--tracking-body);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 16px 0;
    /* a field the focus scrolls into view keeps its ring inside the box */
    scroll-padding: 16px;
  }
  ui-row {
    --row-gap: 12px;
  }
  .field {
    flex: none;
    width: 5.5em;
  }
  ui-text-field {
    flex: 1;
    min-width: 0;
  }
</style>
