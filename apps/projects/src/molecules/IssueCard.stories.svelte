<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import { readText } from '@vos/storybook/kit'
  type Issue = VosApp.Projects.Issue
  import IssueCard from './IssueCard.svelte'
  import { issue } from '../lib/fakeApi'
  import type { Who } from '@vos/kit/members'
  import { ISSUES, who } from '../lib/samples'

  interface Args {
    issue: Issue
    assignee?: Who
    reporter?: Who
    changedBy?: Who
    next?: string
    onopen: () => void
    onadvance: () => void
    ondrag: (dragging: boolean) => void
  }

  const onopen = fn<() => void>()
  const onadvance = fn<() => void>()
  const ondrag = fn<(dragging: boolean) => void>()

  /** One issue on the board. It keeps nothing: a tap and the wish to move it go out. */
  const { Story } = defineMeta({
    title: 'Molecules/IssueCard',
    component: IssueCard,
    tags: ['autodocs'],
    args: { issue: issue(1, 'Write the home page'), next: 'In Progress', onopen, onadvance, ondrag },
    beforeEach: () => {
      onopen.mockClear()
      onadvance.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:260px;padding:12px 0;background:var(--bg-grouped);color:var(--label)">
    <ui-list variant="inset" label="To Do">
      <ui-section>
        <IssueCard {...args} />
      </ui-section>
    </ui-list>
  </div>
{/snippet}

<Story
  name="A task"
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-card-WEB-1'))
    await expect(onopen).toHaveBeenCalledTimes(1)
    await userEvent.click(canvas.getByTestId('projects-card-WEB-1-advance'))
    await expect(onadvance).toHaveBeenCalledTimes(1)
    await expect(canvas.getByTestId('projects-card-WEB-1')).toHaveProperty('subheading', 'WEB-1 · Story')
    await expect(canvas.getByTestId('projects-card-WEB-1-advance')).toHaveProperty('label', 'Move WEB-1 to In Progress')
  }}
/>

<!-- A pressing bug says so. -->
<Story
  name="A pressing bug"
  args={{ issue: issue(2, 'Fix the footer links', { type: 'bug', priority: 'high' }) }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-card-WEB-2')).toHaveProperty('subheading', 'WEB-2 · Bug · High')
  }}
/>

<!-- Assigned to an agent, who changed it last; a person raised it. An agent's avatar is a rounded square. -->
<Story
  name="Assigned to an agent"
  args={{ issue: ISSUES[1]!, assignee: who(ISSUES[1]!.assignee), reporter: who(ISSUES[1]!.reporter), changedBy: who(ISSUES[1]!.updated_by) }}
  play={async ({ canvas }) => {
    await expect(readText(canvas.getByTestId('projects-card-WEB-2-assignee'))).toContain('Assigned to Builder, an agent')
    await expect(readText(canvas.getByTestId('projects-card-WEB-2-reporter'))).toContain('Reported by Grace Hopper')
    await expect(readText(canvas.getByTestId('projects-card-WEB-2-changed-by'))).toContain('Changed by Builder, an agent')
  }}
/>

<!-- Assigned to a person who is no longer active, and raised by an agent that was removed since. -->
<Story
  name="People who are gone"
  args={{ issue: ISSUES[2]!, assignee: who(ISSUES[2]!.assignee), reporter: who(ISSUES[2]!.reporter), changedBy: who(ISSUES[2]!.updated_by) }}
  play={async ({ canvas }) => {
    await expect(readText(canvas.getByTestId('projects-card-WEB-3-assignee'))).toContain('Linus Torvalds (no longer active)')
    await expect(readText(canvas.getByTestId('projects-card-WEB-3-reporter'))).toContain('Unknown member')
  }}
/>

<!-- In the last column there is nowhere further to move it. -->
<Story
  name="Done"
  args={{ issue: issue(5, 'Register the domain', { type: 'story', priority: 'low', status: 'done' }), next: undefined }}
  play={async ({ canvas }) => {
    await expect(canvas.queryByTestId('projects-card-WEB-5-advance')).toBeNull()
  }}
/>
