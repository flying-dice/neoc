<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import SourceCard from "./SourceCard.svelte";
  import { catalog, githubHints, gitlabHints } from "$lib/data/mocks/fixtures";

  /** An app's release source and its settings. */
  const { Story } = defineMeta({
    title: "Organisms/SourceCard",
    component: SourceCard,
    args: { view: catalog, hostLabel: "github.com", hints: githubHints, onsave: async () => {}, onsavesource: async () => true, onremovetoken: () => {}, onsync: () => {}, onremove: () => {} },
    render: narrow,
  });
  type Args = Parameters<typeof SourceCard>[1];
</script>

{#snippet narrow(args: Args)}<div class="w-[36rem]"><SourceCard {...args} /></div>{/snippet}

<Story name="Update available" />
<Story name="Syncing" args={{ busy: { kind: "sync" } }} />
<Story name="GitLab, no token, nothing live" args={{ hostLabel: "gitlab.example.com", hints: gitlabHints, view: { ...catalog, kind: "gitlab", source_title: "GitLab Releases", host: "https://gitlab.example.com", token: false, who: null, auto_deploy: false, update_available: false, releases: [] } }} />
