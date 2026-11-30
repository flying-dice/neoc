---
type: story
importance: "Must have"
---

# Change the port, upstream servers and logging

As the person who runs my home network, I want to choose the port, the upstream servers and whether every question is logged, so that the server fits my network.

## Acceptance criteria

- Settings lists Port, Upstream Servers and Log Every Question, and Docker with the image.
- Port accepts digits only, 1 to 65535; anything else gives "A number from 1 to 65535." and Save stays unavailable.
- Upstream Servers accepts IPv4 and IPv6 addresses separated by commas or spaces; repeats collapse and order is kept; at most 8; an entry that is not an address is named in the sentence that refuses it.
- An empty list is allowed and the screen says that then only the person's own names are answered.
- Each of Port and Upstream Servers is saved on its own with Save, which is unavailable until the value is valid and different; Revert returns to the saved value.
- Log Every Question changes at once, with no Save, and is off by default.
- A change made while the server is on makes the server run on the new settings: the status reads Running with older settings until Docker has made it again, then Answering.
- Saving shows a short confirmation; no time limit is set for the remake (open question).

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [Each setting is saved on its own](../decisions/008-each-setting-is-saved-on-its-own.md)
- Decision: [The product does not promise the order upstream servers are asked](../decisions/011-query-order-is-not-promised.md)
- Decision: [Every change remakes the server](../decisions/012-every-change-remakes-the-server.md)
