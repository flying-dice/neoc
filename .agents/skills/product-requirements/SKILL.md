---
name: product-requirements
description: Refine product briefs, feedback, or existing behavior into user stories, non-functional requirements, UX design, and decisions. Use to build or update a linked Markdown requirements vault in a repository, or author a product requirements page in Confluence or in conversation.
---

# Product requirements

## Refine the input

1. Identify the intended users, their goals, and the problem the product should solve. Ground the vault in the brief, feedback, research, designs, or existing behavior. Keep each page in the product space by describing observable behavior, the user experience, and product trade-offs. Keep implementation choices and test plans with the implementation.
2. Write one story per distinct outcome in the form “As a [role], I want [goal], so that [benefit].” Add concise acceptance criteria that describe what the user can observe when the story is complete. Use MoSCoW for Importance (`Must have`, `Should have`, `Could have`, `Won't have`) and use `TBD` when priority is undecided.
3. Lead each design page that has no prototype with a UX mockup or a consumer-facing API proposal. Use mockups to show the main interaction and any important alternate states. Use API proposals to show the operation, example input, result, and relevant failure behavior. Support the asset with short captions or bullets for details it leaves unclear. Link each story to the designs that support it. For a UI, this is a first sketch to settle intent, and step 5 replaces it with the prototyped design, whose page opens with how it was designed and shows its previews in the design section, not first. For an agent-facing operation, the design is an OpenRPC definition with a rationale, and a table of edge-case semantics marked as proposals.
4. Record settled product decisions with the choice, rationale, date when known, and affected pages. Put the rest on the index, including objective, scope, assumptions, shared non-functional requirements, and open questions. Describe cross-cutting requirements as verifiable product expectations with relevant conditions.
5. **Prototype the UI as the last design stage, before development.** When the product has a screen, invoke the `f7-prototypes` skill once the stories, decisions and index are settled enough to design against. It builds and verifies the Framework7 prototype, runs the independent reviews, and writes the design page and screen grabs into the vault. A UI story is not ready for development until its design page has been through that stage and its open decisions are recorded. Anything the prototype shows to be wrong or unclear goes back into the stories, decisions or index first, then the design is updated. Products with no screen (an agent-facing operation, for example) skip this stage and finish with an API proposal.

Write each acceptance criterion as one independently verifiable outcome. Include a threshold or precondition when it determines what passes. Keep the set small enough to describe completion and put unsettled outcomes under Open Questions. [Atlassian's acceptance criteria guide](https://www.atlassian.com/work-management/project-management/acceptance-criteria)

## Deliver the document

For a repository, use `requirements/` as the vault root, plain Markdown that any editor or repository browser renders, with the relevant product materials. Use the page templates below and create pages only when there is content for them.

| Path in the vault | Template | Content |
| --- | --- | --- |
| `index.md` | [Vault index](assets/vault/index.md.j2) | Status, product context, scope, shared non-functional requirements, open questions, and links grouped by page type |
| `stories/nnn-slug.md` | [Story](assets/vault/story.md.j2) | One user story, its MoSCoW importance, its acceptance criteria, and links to designs |
| `designs/nnn-slug.md` | [Design](assets/vault/design.md.j2) | A UX mockup or consumer-facing API proposal with concise supporting notes |
| `decisions/nnn-slug.md` | [Decision](assets/vault/decision.md.j2) | One product choice, its rationale, and the pages it affects |
| `prototype/index.html` | None (written by `f7-prototypes`) | The single-file Framework7 prototype a UI design is built and verified in |
| `designs/images/` | None | Screen grabs and other images the design pages show |

For a UI design, use the `f7-prototypes` skill (step 5 above) instead of the design template: it builds the prototype, verifies it, and writes the whole `designs/nnn-slug.md` page as its own designer handover. The design template is for pages with no prototype, such as an API proposal or a short UX sketch. Either way the page ends with `## Related` linking its stories and decisions, and `check_links.py` below covers it.

Use a three-digit sort prefix and a descriptive lowercase slug, such as `001-renew-membership.md`. Sequence new pages independently within each folder. Keep existing filenames stable when titles or ordering change. Use relative Markdown links everywhere, never wikilinks (`[[...]]`) or Obsidian embeds, so every page works in a repository browser: `[Renewal flow](../designs/001-renewal-flow.md)`, `![Renewal, light](images/renewal-light.png)`, and `<img src="images/renewal-light.png" width="200" alt="...">` when a preview needs a width. Link to a heading with its GitHub slug, such as `[Verify](#verify)`. Stories link to designs. Decisions link to the stories or designs they affect. Record those relations in a closing `## Related` section, and link back from a design to its stories when that helps the reader, since there are no backlinks. After writing or moving pages, run `python3 -I .agents/skills/product-requirements/scripts/check_links.py <vault>` from the repo root (for example `apps/calculator/requirements`) and fix every broken link and any wikilink it reports.

For Jinja2, load templates from `assets/` and use the variable names in each file. Index link groups take lists of `page` and `title` records. `page` is the numbered filename without `.md`. Relation fields take lists of `page` and `title` records, like the index groups. The index's `non_functional_requirements` field is Markdown prose or a list written in Markdown. `document_status` defaults to `DRAFT`. Use `YYYY-MM-DD` for known dates.

For Confluence, use the [single-page template](assets/requirements.md.j2) as the content structure and the connected Confluence tools for the requested page or space. Follow the connector's authoring guidance and put the primary mockup or API proposal first in Design. Use the same template for an inline draft when the user requests chat output or leaves the destination open.
