---
type: decision
decided_on: 2026-11-30
---

# One shared port for hostnames

Every hostname is served on one shared port, 80 by default. A site's own port is separate and optional. The shared port and the own ports are all different.

## Rationale

A hostname only means something when the browser can leave the port out, so one port shared by all hostnames keeps addresses plain. Own ports give a way in without any name resolution. Keeping every port distinct avoids two sites answering on one port. Judgement.

## Related

- Story: [Open a site's address](../stories/003-open-a-sites-address.md)
- Story: [Add a site](../stories/004-add-a-site.md)
- Story: [Set the port for hostnames](../stories/011-set-the-port-for-hostnames.md)
- Design: [Pages window](../designs/002-pages-window.md)
