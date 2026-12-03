---
type: requirements-index
status: "DRAFT"
---

# Agents product requirements

Agents is where a person on VOS registers coding and operations AI agents that speak the Agent Client Protocol (ACP), then chats with them and watches them think, plan, run tools and change files.

## Objective

Let a person start a conversation with any of their agents in one step, follow what the agent is doing as it does it, and stay in control of what it may do.

## Context

An agent is something that speaks ACP. There are three kinds: **remote** (already running, reached at a `ws://` or `wss://` address), **container** (run from a Docker image, with its own container for each chat) and **program** (a command on this machine). A person registers an agent once, then starts any number of chats with it. A chat is a conversation with one agent: the person's messages, and the agent's text, thoughts, plans, file changes, tool use and requests for permission.

Grounded in a brief for the current app that came from a read of its code, done for this vault. The vault describes the intended product, so where it differs from the shipped app that is not a defect; the questionable differences are Open questions below. No user research was done.

## Stories

- [Browse agents and chats](stories/001-browse-agents-and-chats.md)
- [Add an agent: choose the type first](stories/002-add-an-agent.md)
- [Connect a remote agent](stories/003-connect-a-remote-agent.md)
- [Run an agent in a container](stories/004-run-an-agent-in-a-container.md)
- [Run a program on this machine](stories/005-run-a-program-on-this-machine.md)
- [Edit an agent](stories/006-edit-an-agent.md)
- [Remove an agent](stories/007-remove-an-agent.md)
- [Keep or discard unsaved form changes](stories/008-keep-or-discard-form-changes.md)
- [Start a chat](stories/009-start-a-chat.md)
- [Send a message and follow the reply](stories/010-send-a-message-and-follow-the-reply.md)
- [Answer a permission request](stories/011-answer-a-permission-request.md)
- [Stop the agent](stories/012-stop-the-agent.md)
- [Come back to a chat](stories/013-come-back-to-a-chat.md)
- [Delete a chat](stories/014-delete-a-chat.md)
- [Give an agent environment and MCP servers](stories/015-give-an-agent-secrets-and-tools.md)
- [Give a container agent skills](stories/016-give-a-container-agent-skills.md)
- [Use agents when Docker is not available](stories/017-use-agents-when-docker-is-down.md)
- [Recover from a failure](stories/018-recover-from-a-failure.md)
- [Organise chats](stories/019-organise-chats.md)

## Designs

- [Agents window](designs/001-agents-window.md) (UI; Swift prototype in [prototype/Agents.swift](prototype/Agents.swift))

There is no API proposal: see [Agents has no agent-facing tools](decisions/001-no-agent-facing-tools.md).

## Decisions

- [Agents has no agent-facing tools](decisions/001-no-agent-facing-tools.md)
- [Pick the type first, and keep it](decisions/002-pick-the-type-first-and-keep-it.md)
- [A chat exists once its first message is sent](decisions/003-a-chat-exists-once-its-first-message-is-sent.md)
- [The first line names the chat](decisions/004-the-first-line-names-the-chat.md)
- [Agents and chats, then the chat: two columns that collapse to a stack](decisions/005-two-columns-that-collapse-to-a-stack.md)
- [Secrets stay in the keychain](decisions/006-secrets-stay-in-the-keychain.md)
- [Check the form as you go, and the world on Save](decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
- [Removal says what it takes with it](decisions/008-removal-says-what-it-takes-with-it.md)
- [Permission requests are answered in the conversation](decisions/009-permission-requests-are-answered-in-the-conversation.md)
- [Consecutive tool calls collapse into one row](decisions/010-consecutive-tool-calls-collapse-into-one-row.md)
- [A tap starts a chat, an info button edits](decisions/011-a-tap-starts-a-chat-an-info-button-edits.md)
- [Docker matters only to container agents](decisions/012-docker-matters-only-to-container-agents.md)
- [Long content stays inside its box](decisions/013-long-content-stays-inside-its-box.md)

## Non-functional requirements

- **Accessibility.** Every action is reachable by keyboard. Screen reader users hear each agent's and chat's name and kind, each field error and failure, each new permission request, and the result of Stop, Send and Delete.
- **Responsive layout.** Two columns from 700 points wide; below that one column at a time with a back button. Every function stays available at every width, down to 360 by 420.
- **No sideways overflow.** At every supported width, down to 360 by 420, the page never scrolls or scales sideways, whatever an agent writes or a person types, and pinch zoom stays available. Prose (a message, a reply, a thought, a note) wraps wherever it must, including inside a long word or URL; an agent's name and a chat's title are cut with an ellipsis; a path, an address, an image name and a tool row are cut in the middle so the ending stays; a code block, a table and a permission request's command keep their lines and scroll sideways inside their own box; a field scrolls its own text and keeps it whole. See [Long content stays inside its box](decisions/013-long-content-stays-inside-its-box.md).
- **Reading ground.** The chat transcript and its composer sit on the primary (white) ground, because the transcript is long reading; the sidebar and the forms are grouped cards on the grey. See the same decision.
- **Security.** A token or any keychain-backed value is stored in the keychain, never shown after it is saved, and never appears in a log, an error sentence or a screenshot. An agent address cannot carry a user name or password.
- **Limits.** Name at most 80 characters; address at most 2,000; token at most 4,000; picture PNG, JPEG or WebP only and at most 200,000 characters stored; the chat list shows at most the 200 newest chats; a chat title is at most 48 characters. Each limit holds whatever the entry point.
- **Reliability.** A refused or failed Save never loses what was typed; a failed Send never loses the message. A chat survives closing the window and restarting the app, and reconnects to its agent session when it can.
- **Responsiveness while working.** The transcript keeps the newest item in view while the agent writes, and opens with the newest items first, loading earlier ones on request, so a long chat opens as quickly as a short one.
- **Failures stay local.** Docker being down affects only container agents.

## Out of Scope

- Agents using Agents: no agent-facing tools, no way for an agent to read or start chats ([decision](decisions/001-no-agent-facing-tools.md)).
- Changing an agent's type, importing or exporting agents, and sharing agents between people.
- Running or hosting agents beyond the three kinds, and editing an agent's own configuration.
- Searching, renaming, pinning and exporting chats (a Could-have, [story 019](stories/019-organise-chats.md)).

## Open questions

- Should an agent's type be changeable, with a clear rule for what happens to a container's chats and a keychain token? See [Pick the type first, and keep it](decisions/002-pick-the-type-first-and-keep-it.md).
- Should the form offer **Test Connection** (reach the address, start the command, find the image) before or after Save, instead of discovering a problem on the first chat?
- Which rules should be checked while typing and which at Save? Today the only Save-time check is that a program's folder exists. See [Check the form as you go, and the world on Save](decisions/007-check-the-form-as-you-go-and-the-world-on-save.md).
- Should a chat be searchable, renamable, pinnable or exportable, and should the title be editable? See [Organise chats](stories/019-organise-chats.md).
- The list shows the 200 newest chats. What should happen to older ones: stay reachable (paging, search), or be deleted? Showing 200 and saying nothing about the rest is not settled.
- Is the 30-second wait for an agent that accepts a connection but never answers right, and should the person be able to change it or retry? See [story 010](stories/010-send-a-message-and-follow-the-reply.md).
- Should a tap on an agent's row start a chat (as designed) or open it for editing? See [A tap starts a chat, an info button edits](decisions/011-a-tap-starts-a-chat-an-info-button-edits.md).
- When an agent is edited, should a chat that is already connected be told, or offered a reconnect, instead of changing at its next connection?
- Is the picture limit best stated in kilobytes of the file, not 200,000 characters of stored data?
- Should "Always Allow" be remembered per agent, shown somewhere, and revocable? See [Known limits](designs/001-agents-window.md#known-limits-and-decisions-needed).
- Should environment, header and MCP rows be edited in place (as designed) or on a screen of their own, and should keychain items be chosen from a list instead of typed? See [Known limits](designs/001-agents-window.md#known-limits-and-decisions-needed).
- Should a file change row open a diff, and should a tool row expand to its input and output? See [Known limits](designs/001-agents-window.md#known-limits-and-decisions-needed).
- What is "work in the background", and can a person see it or stop it without deleting the chat?
- What happens to a waiting permission request when the person stops the agent, deletes the chat, or the app restarts? The prototype marks it "Stopped before you answered" on Stop; the other two are undecided.
- May a person send a message while the agent works (queue it, or interrupt)? The prototype allows one message at a time.
- How does a request or a finished reply in a chat that is not open reach the person (a mark on the row, a notification)?
- Does Return send a message, or start a new line as it does in other text areas on iPadOS, with Send as the button? The prototype's Return sends.
- Can a message carry attachments or images? Today a message always has text, so the "New chat" title only appears for a chat with no text.
- How does a person sign in to an agent that needs it, and are agent modes and slash commands shown?
- Which files and terminals may an agent use, and limited to which folder?
- Where does the Docker address belong (a setting of the app or of the engine) instead of the chat's panel?
- Should renaming a container agent need Docker running, and should typed environment values be masked?
- Should the sidebar be hideable at wide widths, and should chats be grouped by agent or by day? See [Known limits](designs/001-agents-window.md#known-limits-and-decisions-needed).
