---
type: story
importance: "Must have"
---

# Add a name

As the person who runs my home network, I want to give a machine a name and an address, so that other machines can reach it by name.

## Acceptance criteria

- Add Name opens a form with Name, Address and a switch Every Name Under It; Add stays unavailable until both fields have text and neither has a known problem.
- A name is stored in lower case without a trailing dot; an address in one spelling (IPv6 in its shortest form, so fd00:0:0:0:0:0:0:12 and fd00::12 are one address). IPv4 and IPv6 are accepted; an IPv4 part with a leading zero (192.168.001.010) is refused. The same name may be added again with a different address.
- A problem is one sentence under the fields, shown after the person leaves a field or presses Return (never while typing), and it says what to do: for example "Only letters, digits, hyphens and dots, like nas.home." or "Not an IP address, like 192.168.1.10 or fd00::10."
- An address (IPv4 or IPv6) typed in the Name field says it belongs in the other field.
- A name already held with the same address is refused with its own sentence; the 501st record is refused with its own sentence.
- After Add, the form closes, the new name is selected and shown even when a search or a filter would have hidden it, and a short confirmation appears.
- A name can be added while the server is off or Docker is unreachable; it is kept and answered once the server runs.

## Related

- Design: [DNS window](../designs/002-dns-window.md)
- Decision: [Names are stored in one form](../decisions/004-names-are-stored-in-one-form.md)
- Decision: [Only address records](../decisions/005-only-address-records.md)
- Decision: [Names and settings stay editable without Docker](../decisions/007-names-and-settings-stay-editable-without-docker.md)
- Decision: [Every change remakes the server](../decisions/012-every-change-remakes-the-server.md)
