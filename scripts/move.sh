#!/bin/sh
# Tells Keycloak that the site has a new address: PUBLIC_URL in .env.
set -eu
cd "$(dirname "$0")/.."
docker compose exec -T keycloak bash -eu <<'SH'
cd /opt/keycloak/bin
config=/tmp/kcadm.config
./kcadm.sh config credentials --config $config --server http://localhost:8080/auth \
    --realm master --user "$KC_BOOTSTRAP_ADMIN_USERNAME" --password "$KC_BOOTSTRAP_ADMIN_PASSWORD"
move() {
    id=$(./kcadm.sh get clients --config $config -r blog -q "clientId=$1" --fields id --format csv --noquotes)
    ./kcadm.sh update "clients/$id" --config $config -r blog -s "redirectUris=[\"$BLOG_URL$2\"]"
}
move blog-web /login/callback
move blog-grafana /grafana/login/generic_oauth
rm $config
echo "Keycloak now answers for $BLOG_URL"
SH
