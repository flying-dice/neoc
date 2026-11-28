<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  import { alertButton, textArea } from '@vos/storybook/kit'
  import IssueDetail from './IssueDetail.svelte'
  type Issue = VosApp.Projects.Issue
  import { ASSIGNABLE, ISSUES, who } from '../lib/samples'
  import { ADA } from '../lib/fakeApi'
  import type { Who } from '../lib/members'
  import type { IssueChanges } from '../lib/projects.svelte'

  interface Args {
    issue: Issue
    assignee?: Who
    reporter?: Who
    changedBy?: Who
    assignable: readonly Who[]
    from: string
    onchange: (issue: Issue, changes: IssueChanges) => void
    onremove: (issue: Issue) => void
    onback: () => void
  }

  const bug = ISSUES[1]!
  // the people on a sample issue, as the page hands them over
  const people = (issue: Issue) => ({
    issue,
    assignee: who(issue.assignee),
    reporter: who(issue.reporter),
    changedBy: who(issue.updated_by),
    assignable: ASSIGNABLE
  })
  const onchange = fn<(issue: Issue, changes: IssueChanges) => void>()
  const onremove = fn<(issue: Issue) => void>()
  const onback = fn<() => void>()

  /** One issue, open. It keeps nothing: each change goes out as it is made. */
  const { Story } = defineMeta({
    title: 'Organisms/IssueDetail',
    component: IssueDetail,
    tags: ['autodocs'],
    args: { ...people(bug), from: 'Board', onchange, onremove, onback },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:560px;background:var(--bg-grouped);color:var(--label);font:var(--type-body)">
    <IssueDetail {...args} />
  </div>
{/snippet}

<Story
  name="A bug"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('projects-issue-key')).toHaveTextContent('WEB-2')
    await expect(textArea(canvas.getByTestId('projects-issue-description'))).toHaveValue('They go nowhere on the pricing page.')
    await userEvent.click(canvas.getByTestId('projects-issue-status').shadowRoot!.querySelector('[data-testid="projects-issue-status-doing"]')!)
    await expect(onchange).toHaveBeenCalledWith(bug, { status: 'doing' })
  }}
/>

<!-- Assigned to an agent, who changed it last; a person raised it. The picker offers the people, then the agents. -->
<Story
  name="Assigning it"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    const picker = canvas.getByTestId('projects-issue-assignee')
    await expect(picker).toHaveProperty('value', 'agents:builder')
    await expect(canvas.getByTestId('projects-issue-reporter')).toHaveProperty('heading', 'Grace Hopper')
    await expect(canvas.getByTestId('projects-issue-changed-by')).toHaveProperty('subheading', 'Changed it last · Agent')
    await userEvent.selectOptions(picker.shadowRoot!.querySelector('select')!, ADA.id)
    await expect(onchange).toHaveBeenCalledWith(bug, { assignee: ADA.id })
    await userEvent.selectOptions(picker.shadowRoot!.querySelector('select')!, '')
    await expect(onchange).toHaveBeenCalledWith(bug, { assignee: '' })
  }}
/>

<!-- Assigned to a person who is no longer active, and raised by an agent that was removed: both said as such. -->
<Story
  name="People who are gone"
  args={people(ISSUES[2]!)}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-issue-assignee-row')).toHaveProperty('subheading', 'No longer active')
    await expect(canvas.getByTestId('projects-issue-assignee')).toHaveProperty('value', 'u-linus')
    await expect(canvas.getByTestId('projects-issue-reporter')).toHaveProperty('heading', 'Unknown member')
  }}
/>

<!-- An issue from before people were kept: nobody on it, and it can still be assigned. -->
<Story
  name="Nobody on it"
  args={people(ISSUES[3]!)}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-issue-assignee')).toHaveProperty('value', '')
    await expect(canvas.queryByTestId('projects-issue-reporter')).toBeNull()
    await expect(canvas.queryByTestId('projects-issue-changed-by')).toBeNull()
  }}
/>

<Story
  name="Deleting asks first"
  tags={['play-only']}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByTestId('projects-issue-remove'))
    await expect(onremove).not.toHaveBeenCalled()
    await userEvent.click(alertButton(canvas.getByTestId('projects-issue-confirm'), 'action'))
    await expect(onremove).toHaveBeenCalledWith(bug)
  }}
/>
