<script module lang="ts">
  import { defineMeta } from '@storybook/addon-svelte-csf'
  import { expect, fn } from 'storybook/test'
  type Settings = VosApp.Pages.Settings
  type Site = VosApp.Pages.Site
  import SiteList from './SiteList.svelte'
  import { NO_FOLDER, SETTINGS, SITES } from '../lib/fakeApi'

  interface Args {
    sites: readonly Site[]
    settings: Settings
    machine: string
    working: boolean
    busy: (site: Site) => boolean
    onadd: () => void
    onedit: (site: Site) => void
    onenable: (site: Site, enabled: boolean) => void
    onopen: (url: string) => void
  }

  const onadd = fn<() => void>()
  const onedit = fn<(site: Site) => void>()

  /** The sites that are hosted, and the way to add one. */
  const { Story } = defineMeta({
    title: 'Organisms/SiteList',
    component: SiteList,
    tags: ['autodocs'],
    args: {
      sites: SITES,
      settings: SETTINGS,
      machine: 'nas.local',
      working: false,
      busy: () => false,
      onadd,
      onedit,
      onenable: fn(),
      onopen: fn()
    },
    argTypes: { busy: { control: false } },
    beforeEach: () => {
      onadd.mockClear()
      onedit.mockClear()
    },
    render: template
  })
</script>

{#snippet template(args: Args)}
  <div style="width:560px;height:480px;background:var(--bg-elevated);color:var(--label);font:var(--type-body)">
    <SiteList {...args} />
  </div>
{/snippet}

<Story
  name="A home server"
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-sites-summary')).toHaveTextContent('3 sites')
    await userEvent.click(canvas.getByTestId('pages-add'))
    await expect(onadd).toHaveBeenCalledTimes(1)
    await userEvent.click(canvas.getByTestId('pages-site-2'))
    await expect(onedit).toHaveBeenCalledWith(SITES[1])
  }}
/>

<Story
  name="No sites"
  args={{ sites: [] }}
  play={async ({ canvas, userEvent }) => {
    await expect(canvas.getByTestId('pages-empty')).toBeVisible()
    await expect(canvas.getByTestId('pages-sites-summary')).toHaveTextContent('No sites')
    await userEvent.click(canvas.getByTestId('pages-add'))
    await expect(onadd).toHaveBeenCalledTimes(1)
  }}
/>

<Story name="One being changed" args={{ working: true, busy: (site: Site) => site.id === 2 }} />

<Story name="One without its folder" args={{ sites: SITES.map((site) => (site.id === 1 ? { ...site, problem: NO_FOLDER } : site)) }} />
