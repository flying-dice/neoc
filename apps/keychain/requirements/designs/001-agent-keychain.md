---
type: design
---

# Agent keychain

## API proposal

A proposal for the surface agents use. Two public operations: one read-only, one that adds. The window's own operations are private. Every value in the examples is an obviously fake sample.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `KeychainItem` | public | `service: string` (what the password is for, at most 200 characters), `account: string` (whose it is, at most 200) |
| `NewKeychainItem` | public | `service`, `account`, `password: string` (1 to 4,000 characters) |
| `OverviewItem` | private | `service`, `account` (the window's list; never a password) |
| `Reveal` | private | `{ password: string }`, for one item, only when the person asks |

An item is identified by its trimmed `service` and `account`. Two items never share both.

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `list_keychain_items` | public | none | `{ items: KeychainItem[] }`, sorted by service then account | no |
| `add_keychain_item` | public | `NewKeychainItem` | `KeychainItem`, echoing service and account as given | yes |
| `_overview` | private | none | `OverviewItem[]` | no |
| `_add` | private | `{ service, account, password? }` (an empty password adopts) | `OverviewItem[]` | yes |
| `_reveal` | private | `{ service, account }` | `{ password }` | no |
| `_remove` | private | `{ service, account }` | `OverviewItem[]` | yes |

Only `_reveal` ever returns a password, and only the window may call it.

### Events

| Event | Visibility | Meaning |
| --- | --- | --- |
| `changed` | private | An agent added an item; an open window refreshes its list. |

The window also reloads when the host reconnects.

### Examples (proposals)

```json
// list_keychain_items
{ "items": [ { "service": "github.com", "account": "ci-bot" }, { "service": "router.home", "account": "admin" } ] }

// add_keychain_item { "service": "printer.home", "account": "alex", "password": "fake-sample-0000" }
{ "service": "printer.home", "account": "alex" }

// add_keychain_item for an item already listed -> error
"This item is here already."

// add_keychain_item where the keychain holds a password already -> error (agent wording)
"The keychain already has a password for this service and account. Ask the person to add it in Keychain."
```

### Edge cases

- The tool description of `list_keychain_items` says passwords are never returned and only the person can look at one in the app.
- `add_keychain_item` never replaces a password the keychain holds, and the password is required, so an agent cannot adopt an existing item ([Never overwrite a password](../decisions/002-never-overwrite-a-password.md)).
- The echoed `service` and `account` are exactly as given, not trimmed, so the agent can match its own request; the stored item is trimmed.
- Errors use the sentences the person sees, except the one that would tell an agent to leave the password empty, which an agent cannot do (see [decision 010](../decisions/010-accept-that-an-agent-learns-an-item-exists.md)): blank service ("Say what the password is for."), blank account ("Say whose password it is."), a missing password, over the limits, a duplicate, an existing password, a locked or refused keychain, or no usable keychain.
- The call may wait while the person answers a permission prompt from the machine.
- Agents cannot reveal a password or delete an item, and the private methods are refused to them.

### Rationale

Listing lets an agent see what exists before adding; adding lets it hand over a credential it was given; nothing here lets it read what the person keeps ([Agents add but never read or delete](../decisions/001-agents-add-but-never-read-or-delete.md)).

## Related

- Story: [List items as an agent](../stories/011-list-items-as-an-agent.md)
- Story: [Add an item as an agent](../stories/012-add-an-item-as-an-agent.md)
- Decision: [Agents add but never read or delete](../decisions/001-agents-add-but-never-read-or-delete.md)
- Decision: [Never overwrite a password](../decisions/002-never-overwrite-a-password.md)
- Decision: [Accept that an agent learns an item exists](../decisions/010-accept-that-an-agent-learns-an-item-exists.md)
- Decision: [The list holds service and account only](../decisions/003-the-list-holds-service-and-account-only.md)
