---
type: requirements-index
status: "DRAFT"
---

# Keychain product requirements

Keychain is where a person keeps the passwords this machine remembers for them, sees them on request, and removes them; agents can see what is kept and add to it, never read it.

## Objective

Let a person trust that a password is kept safely, is seen only when they ask, and is removed when they say so. Let an agent hand over a credential without being able to read or destroy one.

## Context

An item is a service (what the password is for, such as a site, program or machine), an account (whose it is there) and a password. The password lives in the machine's own credential store; the app lists service and account only. People use the Keychain window; agents use two operations.

Grounded in a single read of the current app, done at the user's request, summarised as a brief (items, screens, messages, the two agent operations). This vault describes the intended product from that brief; where a story differs from today's behaviour, the difference is not a defect. No user research exists: everything labelled Judgement in the design is the designer's reasoning.

## Stories

- [Browse items](stories/001-browse-items.md)
- [Browse by account](stories/002-browse-by-account.md)
- [Find an item](stories/003-find-an-item.md)
- [Show a password](stories/004-show-a-password.md)
- [Copy a password](stories/005-copy-a-password.md)
- [Add an item](stories/006-add-an-item.md)
- [Add an item the keychain has](stories/007-adopt-an-existing-item.md)
- [Keep or discard an unsaved item](stories/008-keep-or-discard-an-unsaved-item.md)
- [Delete an item](stories/009-delete-an-item.md)
- [Recover from a failure](stories/010-recover-from-a-failure.md)
- [List items as an agent](stories/011-list-items-as-an-agent.md)
- [Add an item as an agent](stories/012-add-an-item-as-an-agent.md)
- [Know when the keychain is waiting](stories/013-know-when-the-keychain-is-waiting.md)

## Designs

- [Agent keychain](designs/001-agent-keychain.md) (API proposal)
- [Keychain window](designs/002-keychain-window.md) (UI; Swift prototype in [prototype/Keychain.swift](prototype/Keychain.swift))

## Decisions

- [Agents add but never read or delete](decisions/001-agents-add-but-never-read-or-delete.md)
- [Never overwrite a password](decisions/002-never-overwrite-a-password.md)
- [The list holds service and account only](decisions/003-the-list-holds-service-and-account-only.md)
- [Reveal only on request](decisions/004-reveal-only-on-request.md)
- [No editing: delete and add again](decisions/005-no-editing-delete-and-add-again.md)
- [Library, items and item: three columns that collapse to a stack](decisions/006-three-columns-that-collapse-to-a-stack.md)
- [An empty password adopts an existing item](decisions/007-an-empty-password-adopts.md)
- [Delete removes the password itself](decisions/008-delete-removes-the-password-itself.md)
- [Group by account in the sidebar](decisions/009-group-by-account-in-the-sidebar.md)
- [Accept that an agent learns an item exists](decisions/010-accept-that-an-agent-learns-an-item-exists.md)

## Non-functional requirements

- **Secrecy.** A password is never in the list, in an agent's result, in a log, or on screen unless the person pressed Show. It is forgotten on Hide, on leaving the item (choosing another, going back, a search that hides it) and on closing the window, and a late answer from the keychain is discarded. A copy is marked concealed and removed from the clipboard on the same events if still there. Sample values in this vault and its images are obviously fake.
- **Accessibility.** Every action is reachable by keyboard. A screen reader user hears each item's service and account, hears whether a password is hidden or shown, and hears errors, the Copied confirmation and the result of delete.
- **Responsive layout.** Three columns from 900 points wide, two with a Library button from 700, a stack of full-width columns below that. Every function stays available at every width, down to 360 by 420.
- **Waiting.** Showing, adding and deleting may wait on a prompt from the machine; each shows that it is waiting and cannot be repeated meanwhile.
- **Limits.** Service and account at most 200 characters (counted after trimming); password at most 4,000. A character is what a person sees. Each limit is enforced identically, with one sentence, whatever the entry point (window or agent).
- **Reliability.** A refused or failed call never loses what was typed.

## Out of Scope

- Editing or renaming an item; changing a password in place.
- Notes, URLs, categories, favourites, password generation, strength checks, import and export.
- Agents reading a password or deleting an item.
- Sync between machines.

## Open questions

- Should the sidebar group by account at all, or is a plain list with search enough? The grouping is a designer's proposal. See [Known limits](designs/002-keychain-window.md#known-limits-and-decisions-needed).
- Should Copy Password exist, and should the copied text be cleared from the clipboard after a time? See [Known limits](designs/002-keychain-window.md#known-limits-and-decisions-needed).
- Is item identity case-sensitive (`GitHub.com` and `github.com`)? Today only surrounding whitespace is ignored.
- Should a shown password hide itself after a short time, or when the window loses focus?
- Should a person be able to reveal several passwords at once, or only one at a time?
- Should the add sheet offer to show what is being typed in the password field?
- What should the list say about items an agent added, if anything (who and when)? Nothing records it today.
- How should a 200-character service read in the list and the detail title? See [Known limits](designs/002-keychain-window.md#known-limits-and-decisions-needed).
- Should a refusal that is not the person's to fix (locked keychain) offer a Retry in the form, or only the sentence?
- Should an adopted item be marked differently from one kept here? Deleting one removes the password for other programs too; the delete alert says so for every item today.
- Should an agent's "already held" refusal be generic, so it cannot confirm that another program keeps a credential? See [decision 010](decisions/010-accept-that-an-agent-learns-an-item-exists.md).
- Should the clipboard copy expire after a set time, and which time?
