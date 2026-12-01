---
type: story
importance: "Must have"
---

# Send a message and follow the reply

As a person using VOS, I want to send a message and watch the agent work, so that I know what it is doing as it does it.

## Acceptance criteria

- Sending a blank message shows "Write something first." above the composer and creates nothing.
- The first message creates the chat and titles it with the message's first line, clipped to 48 characters; "New chat" stays only if the message has no text.
- A later message moves its chat to the top of the Chats list and leaves its title alone.
- The reply arrives as it is written: Markdown text, thoughts, plan steps marked done, in progress or to do, files changed with lines added and removed, and tool use.
- Consecutive tool uses are shown as one quiet row that says how many.
- A link in a reply opens outside the app.
- While the agent works the transcript ends with "Working…" and the send button is Stop; a second message cannot be sent until the agent has finished or been stopped.
- Each chat, and each blank chat, keeps its own unsent text when the person moves to another.
- If the agent accepts the connection but never answers, the chat stops waiting after a set time and a note says "The agent didn’t answer in time"; the message stays in the transcript so it can be sent again.
- Prose in a message, a reply, a thought and a plan step wraps anywhere, so a long word or URL never widens the chat; a fenced code block and a table keep their lines and scroll sideways inside their own box; a tool row and a changed-file row are one line cut in the middle, and a group of tools keeps its count and "and N more" when its first tool is cut.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [A chat exists once its first message is sent](../decisions/003-a-chat-exists-once-its-first-message-is-sent.md)
- Decision: [The first line names the chat](../decisions/004-the-first-line-names-the-chat.md)
- Decision: [Consecutive tool calls collapse into one row](../decisions/010-consecutive-tool-calls-collapse-into-one-row.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
