#!/bin/sh
set -eu

if [ "$1" = shared ]; then
    exec openresty -g 'daemon off;'
fi

fixture=/usr/local/openresty/nginx/conf/nginx.conf
gateway=/tmp/neoc-neighbors-gateway
mkdir -p "$gateway"
cp /bench/gateway.conf "$gateway/nginx.conf"
: > "$gateway/upstreams.conf"
: > "$gateway/routes.conf"

for number in 1 2 3 4 5 6 7 8 9 10; do
    app=$(printf 'tenant%02d' "$number")
    port=$((18000 + number))
    pool="/tmp/neoc-neighbors-$app"
    mkdir -p "$pool/logs"
    sed -e "s|listen 8080;|listen 127.0.0.1:$port;|" \
        -e "s#tenant(?:0\[1-9\]|10)#$app#" \
        -e "/listen 127.0.0.1:/a add_header X-Bench-App-Pool $app always;" \
        "$fixture" > "$pool/nginx.conf"
    openresty -p "$pool/" -c "$pool/nginx.conf"
    printf 'upstream %s { server 127.0.0.1:%s; keepalive 32; }\n' "$app" "$port" >> "$gateway/upstreams.conf"
    printf 'location /apps/%s/ { proxy_pass http://%s; }\n' "$app" "$app" >> "$gateway/routes.conf"
done

mkdir -p "$gateway/logs"
exec openresty -p "$gateway/" -c "$gateway/nginx.conf" -g 'daemon off;'
