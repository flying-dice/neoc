<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { View } from 'framework7-svelte'
  import { expect, fn, waitFor } from 'storybook/test'
  import IssueDetail from './IssueDetail.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Issue = VosApp.Projects.Issue
  import { ISSUES } from '../lib/samples'
  import type { IssueChanges } from '../lib/projects.svelte'

  /**
   * Wait (up to two seconds) until something holds. It asserts nothing: a failed try inside `waitFor` would be logged as
   * an error, so the assertion comes after.
   */
  async function until(holds: () => boolean): Promise<void> {
    for (let tries = 0; tries < 80 && !holds(); tries++) await new Promise((done) => setTimeout(done, 25))
  }

  interface Args {
    issue: Issue
    from: string
    onchange: (issue: Issue, changes: IssueChanges) => void
    onremove: (issue: Issue) => void
    onback: () => void
  }

  const bug = ISSUES[1]!
  const onchange = fn<(issue: Issue, changes: IssueChanges) => void>()
  const onremove = fn<(issue: Issue) => void>()
  const onback = fn<() => void>()

  type Canvas = { getByTestId(id: string): HTMLElement }
  /** A choice of a smart select's popover, once it has opened over its row. */
  async function option(label: string): Promise<HTMLElement> {
    let found: HTMLElement | undefined
    await until(() => {
      const popover = document.querySelector<HTMLElement>('.smart-select-popover.modal-in')
      found = [...(popover?.querySelectorAll<HTMLElement>('label.item-radio') ?? [])].find((l) => l.textContent?.trim() === label)
      return found !== undefined
    })
    await expect(found, `the choice ${label}`).toBeDefined()
    return found!
  }
  async function up(canvas: Canvas, id: string): Promise<void> {
    await until(() => canvas.getByTestId(id).classList.contains('modal-in'))
    await expect(canvas.getByTestId(id)).toHaveClass('modal-in')
  }

  /** One issue, open. It keeps nothing: each change goes out as it is made. */
  const { Story } = defineMeta({
    title: 'Organisms/IssueDetail',
    component: IssueDetail,
    tags: ['autodocs'],
    args: { issue: bug, from: 'Board', onchange, onremove, onback },
    beforeEach: () => {
      onchange.mockClear()
      onremove.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:600px">
    <Framework7Frame>
      <View init={false}>
        <IssueDetail {...args} />
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="A bug"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('projects-issue-key')).toHaveTextContent('WEB-2')
    await expect(canvas.getByTestId('projects-issue-description').querySelector('textarea')).toHaveValue('They go nowhere on the pricing page.')
    await expect(canvas.getByTestId('projects-issue-status')).toHaveTextContent('To Do')
  }}
/>

<!-- A choice is made in a popover over its row. -->
<Story
  name="Choosing a status"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-issue-status').querySelector('a')!)
    await userEvent.click(await option('In Progress'))
    await waitFor(() => expect(onchange).toHaveBeenCalledWith(bug, { status: 'doing' }))
  }}
/>

<Story
  name="Deleting asks first"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-issue-remove'))
    await up(canvas, 'projects-issue-confirm')
    await expect(onremove).not.toHaveBeenCalled()
    await userEvent.click(canvas.getByTestId('projects-issue-confirm-confirm'))
    await expect(onremove).toHaveBeenCalledWith(bug)
  }}
/>
