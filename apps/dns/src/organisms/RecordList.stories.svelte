<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  type DnsRecord = VosApp.Dns.Record
  import RecordList from './RecordList.svelte'
  import { RECORDS } from '../lib/fakeApi'

  interface Args {
    records: readonly DnsRecord[]
    working: boolean
    removing: (record: DnsRecord) => boolean
    oncompose: () => void
    onremove: (record: DnsRecord) => void
  }

  const onremove = fn<(record: DnsRecord) => void>()
  const oncompose = fn<() => void>()

  /** The names the server answers for, with the way to add one. */
  const { Story } = defineMeta({
    title: 'Organisms/RecordList',
    component: RecordList,
    tags: ['autodocs'],
    args: {
      records: RECORDS,
      working: false,
      removing: () => false,
      oncompose,
      onremove
    },
    argTypes: { removing: { control: false } },
    beforeEach: () => {
      onremove.mockClear()
      oncompose.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:560px;height:420px;background:var(--bg);color:var(--label);font:var(--type-body)">
    <RecordList {...args} />
  </div>
{/snippet}

<Story
  name="A home network"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('dns-records-summary')).toHaveTextContent('4 names')
    await userEvent.click(canvas.getByTestId('dns-record-3-remove'))
    await expect(onremove).toHaveBeenCalledWith(RECORDS[2])
    await userEvent.click(canvas.getByTestId('dns-add'))
    await expect(oncompose).toHaveBeenCalledTimes(1)
  }}
/>

<Story
  name="No names"
  args={{ records: [] }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('dns-empty')).toBeVisible()
    await expect(canvas.queryByTestId('dns-records-summary')).toBeNull()
    await userEvent.click(canvas.getByTestId('dns-add'))
    await expect(oncompose).toHaveBeenCalledTimes(1)
  }}
/>

<Story name="One being deleted" args={{ working: true, removing: (record: DnsRecord) => record.id === 3 }} />
