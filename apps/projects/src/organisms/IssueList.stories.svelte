<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { Page, View } from 'framework7-svelte'
  import { expect, fn } from 'storybook/test'
  import IssueList from './IssueList.svelte'
  import Framework7Frame from '../templates/Framework7Frame.svelte'
  type Issue = VosApp.Projects.Issue
  import { ISSUES } from '../lib/samples'

  interface Args {
    issues: readonly Issue[]
    draft: string
    onopen: (issue: Issue) => void
    ondraft: (text: string) => void
    onadd: () => void
  }

  const web = ISSUES.filter((i) => i.project === 1)
  const onopen = fn<(issue: Issue) => void>()
  const ondraft = fn<(text: string) => void>()
  const onadd = fn<() => void>()

  /** Every issue of a project, in the order they were added. */
  const { Story } = defineMeta({
    title: 'Organisms/IssueList',
    component: IssueList,
    tags: ['autodocs'],
    args: { issues: web, draft: '', onopen, ondraft, onadd },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:640px;height:460px">
    <Framework7Frame>
      <View init={false}>
        <Page noNavbar>
          <IssueList {...args} />
        </Page>
      </View>
    </Framework7Frame>
  </div>
{/snippet}

<Story
  name="With issues"
  play={async ({ canvas, userEvent }) => {
    const row = canvas.getByTestId('projects-issue-row-WEB-2')
    await expect(row.querySelector('.item-footer')).toHaveTextContent('WEB-2 · Bug · High')
    await expect(row.querySelector('.item-after')).toHaveTextContent('To Do')
    await userEvent.click(row.querySelector('a')!)
    await expect(onopen).toHaveBeenCalledWith(web[1])
  }}
/>

<Story
  name="Empty"
  args={{ issues: [] }}
  play={async ({ canvas }) => {
    await expect(canvas.getByTestId('projects-issues-empty')).toBeVisible()
  }}
/>
