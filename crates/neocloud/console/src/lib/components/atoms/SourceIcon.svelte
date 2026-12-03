<script lang="ts">
  import { IconBrandGithub, IconBrandGitlab, IconPackage } from "@tabler/icons-svelte-runes";

  /** The brand mark of a release host; a package for any other. */
  let { kind, class: className = "", testid = "source-icon" }: { kind: string; class?: string; testid?: string } = $props();
</script>

{#if kind === "github"}<IconBrandGithub data-testid={testid} class={className} />{:else if kind === "gitlab"}<IconBrandGitlab data-testid={testid} class={className} />{:else}<IconPackage data-testid={testid} class={className} />{/if}
