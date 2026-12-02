<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import { IconPlus, IconSearch } from "@tabler/icons-svelte-runes";
  import { Badge } from "./badge";
  import * as Breadcrumb from "./breadcrumb";
  import { Button } from "./button";
  import * as Card from "./card";
  import * as Dialog from "./dialog";
  import { Input } from "./input";
  import { Label } from "./label";
  import { Separator } from "./separator";
  import { Skeleton } from "./skeleton";
  import * as Table from "./table";
  import { Textarea } from "./textarea";
  import * as ToggleGroup from "./toggle-group";

  /** The shadcn-svelte (vega preset) primitives the console uses. The sidebar is covered by the AppSidebar organism. */
  const { Story } = defineMeta({ title: "Atoms/UI primitives" });
</script>

<Story name="Button">
  {#snippet template()}
    <div class="flex flex-wrap items-center gap-2">
      <Button>Default</Button>
      <Button variant="outline">Outline</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="ghost">Ghost</Button>
      <Button variant="destructive">Destructive</Button>
      <Button size="sm"><IconPlus /> Small</Button>
      <Button size="icon" aria-label="Search"><IconSearch /></Button>
      <Button disabled>Disabled</Button>
      <Button href="#/">As a link</Button>
    </div>
  {/snippet}
</Story>

<Story name="Badge">
  {#snippet template()}
    <div class="flex flex-wrap items-center gap-2">
      <Badge>Default</Badge><Badge variant="secondary">Secondary</Badge><Badge variant="outline">Outline</Badge><Badge variant="destructive">Destructive</Badge>
    </div>
  {/snippet}
</Story>

<Story name="Form controls">
  {#snippet template()}
    <div class="grid max-w-sm gap-3">
      <Label for="story-name">Name</Label>
      <Input id="story-name" placeholder="my-project" />
      <Input type="password" value="secret" aria-label="Password" />
      <Input disabled value="Disabled" aria-label="Disabled" />
      <Textarea placeholder="A longer text" class="font-mono text-xs" />
      <ToggleGroup.Root type="single" variant="outline" value="light">
        <ToggleGroup.Item value="light">Light</ToggleGroup.Item>
        <ToggleGroup.Item value="dark">Dark</ToggleGroup.Item>
        <ToggleGroup.Item value="system">System</ToggleGroup.Item>
      </ToggleGroup.Root>
    </div>
  {/snippet}
</Story>

<Story name="Card">
  {#snippet template()}
    <Card.Root class="max-w-md">
      <Card.Header><Card.Title class="text-base">A card</Card.Title><Card.Description>With a description under its title.</Card.Description></Card.Header>
      <Card.Content class="text-sm">Content goes here.</Card.Content>
    </Card.Root>
  {/snippet}
</Story>

<Story name="Table">
  {#snippet template()}
    <Table.Root>
      <Table.Header><Table.Row><Table.Head>Port</Table.Head><Table.Head>Adapter</Table.Head></Table.Row></Table.Header>
      <Table.Body>
        <Table.Row><Table.Cell class="font-medium">cache</Table.Cell><Table.Cell class="font-mono text-xs">postgres</Table.Cell></Table.Row>
        <Table.Row><Table.Cell class="font-medium">queue</Table.Cell><Table.Cell class="font-mono text-xs">kafka</Table.Cell></Table.Row>
      </Table.Body>
    </Table.Root>
  {/snippet}
</Story>

<Story name="Skeleton and separator">
  {#snippet template()}
    <div class="grid max-w-sm gap-3"><Skeleton class="h-9 w-44" /><Skeleton class="h-24 rounded-xl" /><Separator /><Separator orientation="vertical" class="h-6" /></div>
  {/snippet}
</Story>

<Story name="Breadcrumb">
  {#snippet template()}
    <Breadcrumb.Root>
      <Breadcrumb.List>
        <Breadcrumb.Item><Breadcrumb.Link href="#/">Projects</Breadcrumb.Link></Breadcrumb.Item>
        <Breadcrumb.Separator />
        <Breadcrumb.Item><Breadcrumb.Page>notes</Breadcrumb.Page></Breadcrumb.Item>
      </Breadcrumb.List>
    </Breadcrumb.Root>
  {/snippet}
</Story>

<Story name="Dialog">
  {#snippet template()}
    <Dialog.Root open={true}>
      <Dialog.Content>
        <Dialog.Header><Dialog.Title>A dialog</Dialog.Title><Dialog.Description>Opened for the story.</Dialog.Description></Dialog.Header>
        <Dialog.Footer><Button variant="outline">Cancel</Button><Button>Save</Button></Dialog.Footer>
      </Dialog.Content>
    </Dialog.Root>
  {/snippet}
</Story>
