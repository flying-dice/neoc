# neoc and NeoCloud guides

Use the **neoc** column when you run a Luau script yourself. Use **NeoCloud** when you deploy an app to a node. Each guide links to the dated finding behind its advice.

| What do you want to know? | neoc | NeoCloud |
| --- | --- | --- |
| How do I start a local node and recover a failed first boot? | — | [Starting a node](running-a-node/neocloud.md) |
| How do I run a production and a development copy of my apps on one node? | — | [Namespaces](namespaces/neocloud.md) |
| Which setting or code change should I try? | [Tuning a module](tuning/neoc.md) | [Tuning request concurrency](tuning/neocloud.md) |
| What performance has actually been measured? | [Warm module calls](performance/neoc.md) | [Service throughput and tail latency](performance/neocloud.md) |
| What can I use when my code starts? | [Script environment](lua-vm-default-env/neoc.md) | [App environment](lua-vm-default-env/neocloud.md) |
| Who decides what my code may load? | [Script permissions](permissions/neoc.md) | [App grants](permissions/neocloud.md) |
| How do I write, test and ship a native module, start to finish? | [Native modules: scaffold to release](native-modules/neoc.md) | [Native libraries in sealed apps](native-modules/neocloud.md) |
| How do I add a capability to the VM? | [Extending neoc](extending-vm/neoc.md) | [Extending NeoCloud](extending-vm/neocloud.md) |
| Will my Lute code run on neoc, and where does it differ? | [Running Lute code on neoc](lute-compat/neoc.md) | [Lute modules in an app (only `@lute/crypto` digests)](lute-compat/neocloud.md) |
| How do I use or publish a Luau package? | [Packages](packages/neoc.md) | [Packages in an app](packages/neocloud.md) |
| Which name or address should I pass to `require`? | [Module names and lookup](require-uri/neoc.md) | [Resource URIs](require-uri/neocloud.md) |
| How do files, folders and `fs.watch` behave? | [Files and folders](fs/neoc.md) | [Not offered to apps yet](fs/neocloud.md) |
| How do my editor and my agent see every API's types? | [Types in your editor](types/neoc.md) | [Types for an app](types/neocloud.md) |
| How do I read and write YAML? | [YAML in neoc](yaml/neoc.md) | [YAML in a NeoCloud app](yaml/neocloud.md) |
