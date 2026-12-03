---
type: story
importance: "Must have"
---

# Reach an app by path or by its own host name

As a visitor or an app developer, I want an app to answer at a path or at its own host name, so that I can open it, link to it and put a domain in front of it.

## Acceptance criteria

- `/apps/<app>/…` and `<app>.<domain>/…` reach the live revision; `/apps/<app>@<revision>/…` and `<revision>.<app>.<domain>/…` reach one stored revision.
- A GET or HEAD for a file under the app's `public/` folder is answered from the revision before the app's handler runs; `/` serves `public/index.html`.
- Every answer from an app carries `x-neocloud-node` and `x-neocloud-revision`.
- A handler may answer with text (200), a JSON handle (200, JSON), `http.response(status, body, headers)`, a plain table of plain values (200, JSON) or nothing (204); anything else is a 500 that says what is allowed.
- An app with no HTTP handler answers 501 `the app registered no http handler`, a handler that raises answers 500 with the error, and an app a node cannot load answers 502.
- A request body over 8 MiB is refused with 413.
- An unknown app or revision answers 404; a host that is neither an app's nor under the app domain answers 404 (`use /apps/<app>/, <app>.<domain> or /console/`), except `/`, which redirects to the console.

**Status today:** criteria 1, 2, 3, 4, 5, 6, 7 met.

Evidence from the code: (1) the domain is `localhost` unless `--app-domain` is set. (2) content types are known for `.html`, `.css`, `.js`, `.json` and `.svg`, and everything else is served as plain text.

## Notes

Streaming responses and WebSockets are not offered; the request and the answer are whole. Images and other binary files cannot be part of an app today ([Open Questions](../index.md#contradictions-between-decisions-readme-and-code)).

## Related

- Design: [Control API and MCP operations](../designs/002-control-api-and-mcp.md)
- Design: [Command line and node settings](../designs/009-command-line-and-node-settings.md)
- Story: [Preview a revision before it is live](006-preview-a-revision-before-it-is-live.md)
