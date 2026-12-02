<script lang="ts">
  import { IconBrandGithub, IconBrandGitlab, IconPackage } from "@tabler/icons-svelte-runes";

  /** The brand mark of a release host; a package for any other. */
  let { kind, class: className = "" }: { kind: string; class?: string } = $props();
</script>

{#if kind === "github"}<IconBrandGithub class={className} />{:else if kind === "gitlab"}<IconBrandGitlab class={className} />{:else}<IconPackage class={className} />{/if}
