#!/usr/bin/env bash
# Run the NeoCloud Docker specs with real Valkey and Kafka endpoints.
set -euo pipefail

if (( $# == 0 )); then
    echo "Usage: $0 COMMAND [ARGUMENT ...]" >&2
    exit 2
fi
valkey_image=valkey/valkey:8-alpine@sha256:9971099af41c36e887aabdfe22b80c0fe45df949163dfc9cb434febc57cfc3fc
kafka_image=docker.redpanda.com/redpandadata/redpanda:v24.2.7@sha256:82a69763bef8d8b55ea5a520fa1b38f993908ef68946819ca1aed43541824c48
valkey=
kafka=
cleanup() {
    if [[ -n "$kafka" ]]; then docker rm -f "$kafka" >/dev/null 2>&1 || true; fi
    if [[ -n "$valkey" ]]; then docker rm -f "$valkey" >/dev/null 2>&1 || true; fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Every spec node has an isolated Compose network. It reaches these two
# shared test endpoints through the same host gateway as its release fixtures.
valkey_port=${NEOCLOUD_FEATURE_VALKEY_PORT:-26379}
kafka_port=${NEOCLOUD_FEATURE_KAFKA_PORT:-29092}
valkey=$(docker run -d --rm --name "feature-api-valkey-$$" --publish "$valkey_port:6379" "$valkey_image" \
    valkey-server --requirepass feature-api-fixture)
kafka=$(docker run -d --rm --name "feature-api-kafka-$$" --publish "$kafka_port:9092" \
    --add-host host.docker.internal:host-gateway "$kafka_image" \
    redpanda start --overprovisioned --smp=1 --memory=512M --reserve-memory=0M --node-id=0 --check=false \
    --kafka-addr=0.0.0.0:9092 --advertise-kafka-addr="host.docker.internal:$kafka_port")

for ((attempt = 1; attempt <= 40; attempt++)); do
    if docker exec "$valkey" valkey-cli --no-auth-warning -a feature-api-fixture ping | grep -qx PONG &&
        docker exec "$kafka" rpk cluster health | grep -q 'Healthy:.*true'; then
        export NEOCLOUD_SPEC_VALKEY_URL="redis://:feature-api-fixture@host.docker.internal:$valkey_port"
        export NEOCLOUD_SPEC_KAFKA_BROKERS="host.docker.internal:$kafka_port"
        export NEOCLOUD_SPEC_KAFKA_IMAGE="$kafka_image"
        "$@"
        exit
    fi
    sleep 1
done

docker logs "$valkey" >&2 || true
docker logs "$kafka" >&2 || true
echo "NeoCloud adapter dependencies did not become ready" >&2
exit 1
