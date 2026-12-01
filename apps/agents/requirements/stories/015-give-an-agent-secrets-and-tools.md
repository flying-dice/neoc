---
type: story
importance: "Should have"
---

# Give an agent environment and MCP servers

As a person using VOS, I want to give an agent environment values and extra tools without typing secrets into a form.

## Acceptance criteria

- Container and program agents have Environment rows: a name and either a typed value or a keychain item named by service and account.
- A keychain row shows the service and account and never the secret.
- Names are unique; a duplicate, or a value with no name, is refused in the section's footer in one sentence.
- Any agent can have MCP servers: a program (name, command, arguments, environment) or a web address (name, http or https address, headers); names are unique and a missing command or a non-http address is refused in the footer.
- Environment and header rows take a typed value or a keychain item in the same way.
- An environment name or value, a keychain service or account, and an MCP server's name, command or address stay on one row and scroll inside their field (cut in the middle where only shown); a row never grows wider than the form.

## Related

- Design: [Agents window](../designs/001-agents-window.md)
- Decision: [Secrets stay in the keychain](../decisions/006-secrets-stay-in-the-keychain.md)
- Decision: [Check the form as you go, and the world on Save](../decisions/007-check-the-form-as-you-go-and-the-world-on-save.md)
- Decision: [Long content stays inside its box](../decisions/013-long-content-stays-inside-its-box.md)
