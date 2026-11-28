<!-- @organism SkillLibrary — the skills: each by its name and what it is for (or its files, when its SKILL.md does not say), a tap opens it to change, and the way to add one -->
<script lang="ts">
  import { filesOf } from '../lib/form'

  type Skill = VosApp.Skills.Skill

  interface Props {
    skills: readonly Skill[]
    /** Open the skill form: to change the skill given, or to add one (null). */
    onedit: (skill: Skill | null) => void
  }

  let { skills, onedit }: Props = $props()

  let section: HTMLElement | undefined

  /** Put the focus on the control with this test id (the row that opened the form), or on Add Skill when it is gone. */
  export function focusOn(testid: string): void {
    const find = (id: string): HTMLElement | null | undefined => section?.querySelector<HTMLElement>(`[data-testid="${id}"]`)
    const target = find(testid) ?? find('skills-add')
    if (target && 'focusRow' in target) (target as HTMLElement & { focusRow(): void }).focusRow()
    else target?.shadowRoot?.querySelector('button')?.focus()
  }
</script>

<section class="library" aria-label="Skills" bind:this={section} data-testid="skills-library">
  <div class="bar">
    <h1 class="ios-large-title">Skills</h1>
  </div>
  <div class="fields">
    {#if skills.length === 0}
      <ui-empty-state icon="bolt" heading="No Skills" message="Skills you add appear here, each a SKILL.md and the files beside it.">
        <!-- ui-button is a button (its own role and keys); Svelte cannot see inside it -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <ui-button slot="action" variant="filled" hit onclick={() => onedit(null)} data-testid="skills-add">Add Skill…</ui-button>
      </ui-empty-state>
    {:else}
      <ui-list variant="inset" label="Skills">
        <ui-section footer="A skill is a SKILL.md and the files beside it. The apps that run agents give their agents the skills listed here.">
          {#each skills as skill (skill.id)}
            <ui-row heading={skill.name} subheading={skill.description || filesOf(skill)} tappable chevron onpress={() => onedit(skill)} data-testid="skills-skill-{skill.id}"></ui-row>
          {/each}
          <ui-row heading="Add Skill…" action tappable onpress={() => onedit(null)} data-testid="skills-add"></ui-row>
        </ui-section>
      </ui-list>
    {/if}
  </div>
</section>

<style>
  .library {
    box-sizing: border-box;
    height: 100%;
    /* the top clears the window's grabber, which the shell draws over the frame */
    padding-top: 28px;
    display: flex;
    flex-direction: column;
  }
  .bar {
    padding: 0 16px 8px;
  }
  h1 {
    margin: 0;
  }
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    --list-inset: 16px;
    padding: 8px 0 16px;
  }
</style>
