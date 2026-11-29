<!-- @molecule Question — an action sheet that asks before something is lost: what is at stake, the button that goes ahead (red when it destroys) and the one that does not; Escape is the one that does not -->
<script lang="ts">
  import { Actions, ActionsButton, ActionsGroup, ActionsLabel } from 'framework7-svelte'
  import { animate } from '../lib/framework7'

  interface Props {
    open: boolean
    /** What is asked, and what follows from it. */
    heading: string
    message?: string
    /** The button that goes ahead (Delete, Discard Changes); it is red. */
    action: string
    /** The button that does not (Cancel, Keep Editing). */
    keep?: string
    /** The test id of the sheet; its buttons' are this with `-<confirm>` and `-<cancel>`. */
    testid: string
    confirm?: string
    cancel?: string
    onconfirm: () => void
    oncancel: () => void
  }

  let { open, heading, message, action, keep = 'Cancel', testid, confirm = 'confirm', cancel = 'cancel', onconfirm, oncancel }: Props = $props()

  // the sheet is a list of plain boxes: they are buttons for the keyboard too
  const press = (e: KeyboardEvent): void => {
    if (e.key !== 'Enter' && e.key !== ' ') return
    e.preventDefault()
    ;(e.currentTarget as HTMLElement).click()
  }
  // a choice was made: what closes the sheet afterwards is not a second answer
  let answered = false
</script>

<Actions
  opened={open}
  animate={animate()}
  closeOnEscape
  role="dialog"
  aria-label={heading}
  onactionsopen={(sheet?: { el: HTMLElement }) => {
    answered = false
    // the focus goes to the first choice as the sheet comes up
    sheet?.el.querySelector<HTMLElement>('.actions-button')?.focus()
  }}
  onactionsopened={(sheet?: { el: HTMLElement }) => sheet?.el.querySelector<HTMLElement>('.actions-button')?.focus()}
  onactionsclosed={() => {
    if (!answered) oncancel()
  }}
  data-testid={testid}
>
  <ActionsGroup>
    <ActionsLabel>
      <span class="heading">{heading}</span>
      {#if message}<span class="message">{message}</span>{/if}
    </ActionsLabel>
    <ActionsButton
      color="red"
      role="button"
      tabindex={0}
      onkeydown={press}
      onclick={() => {
        answered = true
        onconfirm()
      }}
      data-testid="{testid}-{confirm}"
    >
      {action}
    </ActionsButton>
  </ActionsGroup>
  <ActionsGroup>
    <ActionsButton
      strong
      role="button"
      tabindex={0}
      onkeydown={press}
      onclick={() => {
        answered = true
        oncancel()
      }}
      data-testid="{testid}-{cancel}"
    >
      {keep}
    </ActionsButton>
  </ActionsGroup>
</Actions>

<style>
  .heading {
    display: block;
    font-weight: 600;
  }
  .message {
    display: block;
    margin-top: 2px;
  }
</style>
