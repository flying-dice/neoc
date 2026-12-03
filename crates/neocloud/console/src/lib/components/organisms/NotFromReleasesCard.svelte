<script lang="ts">
  import { Button } from "$lib/components/ui/button";
  import * as Card from "$lib/components/ui/card";
  import { projectsHref } from "$lib/links";

  // Shown on the releases page of an app that is not in the catalog.
</script>

<Card.Root data-testid="not-from-releases-card" class="max-w-xl">
  <Card.Header>
    <Card.Title class="text-base">Not from releases</Card.Title>
    <Card.Description>This app is deployed directly. To install an app from GitHub or GitLab releases, use <strong>Add from releases</strong> on the Projects page: it takes the host, the repository and a token.</Card.Description>
  </Card.Header>
  <Card.Content class="flex gap-2">
    <Button data-testid="not-from-releases-projects" size="sm" variant="outline" href={projectsHref}>Projects</Button>
  </Card.Content>
</Card.Root>
