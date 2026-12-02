---
type: decision
decided_on: 2026-12-02
---

# Ports with swappable adapters, chosen by configuration

`--valkey-url` moves the cache to Valkey; `--kafka-brokers` moves queues to Kafka; telemetry and source are ports too. Only the binary chooses adapters.

## Rationale

Operators scale a part without changing apps, and the cache and queue keep one behaviour across adapters, checked by conformance suites.

## Related

- Story: [Use a fast cache and swap its backend](../stories/026-use-a-fast-cache-and-swap-its-backend.md)
- Story: [Move queues onto Kafka](../stories/027-move-queues-onto-kafka.md)
- Story: [See an app's logs and send them elsewhere](../stories/028-see-an-app-s-logs-and-send-them-elsewhere.md)
