<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { IconClock, IconCode } from "@tabler/icons-svelte-runes";
  import GlanceLink from "./GlanceLink.svelte";

  /** One line of the project summary: an icon and a count, a link when it has an href. */
  const { Story } = defineMeta({ title: "Molecules/GlanceLink", component: GlanceLink });
</script>

<Story name="Link">
  {#snippet template()}<div class="w-64 text-sm"><GlanceLink icon={IconCode} href="#/p/notes/code">6 Luau modules</GlanceLink></div>{/snippet}
</Story>
<Story name="Plain">
  {#snippet template()}<div class="w-64 text-sm"><GlanceLink icon={IconClock}>no cron triggers</GlanceLink></div>{/snippet}
</Story>
