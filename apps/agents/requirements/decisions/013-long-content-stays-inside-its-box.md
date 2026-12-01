---
type: decision
decided_on: 2026-12-01
---

# Long content stays inside its box

Whatever an agent writes or a person types, the page never scrolls or scales sideways. Prose wraps wherever it must; a name or a title is cut with an ellipsis; a path, an address, an image name or a tool row is cut in the middle so its ending stays; a code block, a table and a permission request's command keep their lines and scroll sideways inside their own box; a text field scrolls its own text. The chat is read on the primary (white) ground, and the sidebar and the forms stay grouped on the grey.

## Rationale

The first build of the Skills page on a phone let one very long word or URL make its column about 1,980 points wide on a 393-point screen, and the whole page could be panned and scaled sideways, because nothing in that design said what happens to content wider than the screen. Agents is more exposed to the same fault. An agent writes the transcript, so a chat is full of long paths, URLs, commands, code blocks and tables that nobody chose to keep short, and people paste the same into their own messages. The prototype showed how easily it happens: the first version of its code box let its text set the width, and one wide code line made every paragraph of the reply wider than the phone.

One rule for each kind of content:

- **Prose** (a message, a reply, a thought, a plan step, a note, a footer or an alert): wraps anywhere, including inside a word or URL that has no break.
- **Names and titles** (an agent's name, at most 80 characters; a chat's title, at most 48): one line, cut at the end. The kind of agent is in its details and the whole title is the chat's title.
- **Paths, addresses, image names and commands shown in a row or a strip** (a changed file, a tool row, an agent's address or command, an image): one line, cut in the middle so the ending, which is the file name, the port and path or the tag, stays. A group of tools cuts only its first tool: "3 tools:" and "and 2 more" are never cut.
- **Code blocks, tables and the command in a permission request**: kept whole, scrolling sideways inside their box. A command is not cut or wrapped because the person must be able to read all of it before allowing it.
- **Form fields**: one line; a value longer than the field scrolls inside it, is kept whole when saved, and is never shortened by the form.
- **Pinch zoom stays available**: the rule is about the layout never being wider than the screen.

Reading ground: the transcript and the composer sit on the primary (white) ground, as the Skills and Notebooks bodies do, because the transcript is long reading. The sidebar and the forms are made of grouped cards and stay on the grouped grey. The plan card, the changed-file row and the permission request are cards on the white transcript and use the grouped fill so they read as cards.

## Related

- Stories: [Browse agents and chats](../stories/001-browse-agents-and-chats.md), [Add an agent](../stories/002-add-an-agent.md), [Connect a remote agent](../stories/003-connect-a-remote-agent.md), [Run an agent in a container](../stories/004-run-an-agent-in-a-container.md), [Start a chat](../stories/009-start-a-chat.md), [Send a message and follow the reply](../stories/010-send-a-message-and-follow-the-reply.md), [Answer a permission request](../stories/011-answer-a-permission-request.md), [Give an agent environment and MCP servers](../stories/015-give-an-agent-secrets-and-tools.md)
- Decision: [Consecutive tool calls collapse into one row](010-consecutive-tool-calls-collapse-into-one-row.md)
- Design: [Agents window](../designs/001-agents-window.md)
