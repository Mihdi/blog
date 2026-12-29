#!/bin/sh
# Starts the whole blog. The first time, it also makes up every password.
set -eu
cd "$(dirname "$0")"
secret() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }
if [ ! -f .env ]; then
    umask 077
    cat > .env <<ENV
# Written by start.sh. Keep it to yourself.

# The address people type. After changing it, see "Going online" in README.md.
PUBLIC_URL=http://localhost:8080
HTTP_PORT=8080

# Signing in at /login, as "admin". Only read when the site is first made.
ADMIN_PASSWORD=$(secret | cut -c1-20)

# Contact messages. Without SMTP_HOST they land in the test inbox at
# http://localhost:8025. SMTP_TLS is none, starttls (port 587) or tls (465).
#CONTACT_TO=mehdi6.oueslati+blog_contact@gmail.com
#MAIL_FROM=Blog <blog@your.domain>
#SMTP_HOST=
#SMTP_PORT=587
#SMTP_TLS=starttls
#SMTP_USERNAME=
#SMTP_PASSWORD=

# The sample articles are published once, when the blog is empty. Set
# SEED_DIR= (nothing) before the first start to do without them.
#SEED_DIR=

DB_PASSWORD=$(secret)
KEYCLOAK_DB_PASSWORD=$(secret)
READER_DB_PASSWORD=$(secret)
KEYCLOAK_ROOT_PASSWORD=$(secret)
WEB_CLIENT_SECRET=$(secret)
GRAFANA_CLIENT_SECRET=$(secret)
GRAFANA_ADMIN_PASSWORD=$(secret)
ENV
fi
docker compose up -d --build --wait "$@"
value() { sed -n "s/^$1=//p" .env; }
echo
echo "The blog:    $(value PUBLIC_URL)"
echo "Sign in:     $(value PUBLIC_URL)/login  (admin / $(value ADMIN_PASSWORD))"
echo "Test inbox:  http://localhost:8025"
