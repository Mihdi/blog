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
#CONTACT_TO=hdi@oueslati.me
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
ENV
fi
# Added on its own, so that a blog from before the mail server gets it too.
if ! grep -q '^MAIL_ROOT_PASSWORD=' .env; then
    cat >> .env <<ENV

# Your own mail server, off until compose.mail.yaml is in COMPOSE_FILE. See
# "Your own mail" in README.md. The mailbox is MAIL_USER@MAIL_DOMAIN, and
# MAIL_PASSWORD is only read when it is first made.
MAIL_DOMAIN=oueslati.me
MAIL_USER=hdi
MAIL_PASSWORD=$(secret | cut -c1-20)
MAIL_ROOT_PASSWORD=$(secret)
MAIL_BLOG_PASSWORD=$(secret)

# For a host that blocks port 25: a provider that passes your mail on.
#MAIL_RELAY_HOST=
#MAIL_RELAY_PORT=587
#MAIL_RELAY_USERNAME=
#MAIL_RELAY_PASSWORD=
ENV
fi
docker compose up -d --build --wait "$@"
value() { sed -n "s/^$1=//p" .env; }
own_mail() { value COMPOSE_FILE | grep -q 'compose\.mail\.yaml'; }
if own_mail; then
    docker compose run --rm --build mail-setup
    # New ports and names only count after a restart.
    docker compose restart stalwart
fi
echo
echo "The blog:    $(value PUBLIC_URL)"
echo "Sign in:     $(value PUBLIC_URL)/login  (admin / $(value ADMIN_PASSWORD))"
if own_mail; then
    echo "Mailbox:     $(value MAIL_USER)@$(value MAIL_DOMAIN)  ($(value MAIL_PASSWORD), unless you changed it)"
    echo "Mail server: http://localhost:8026/admin  (root / $(value MAIL_ROOT_PASSWORD))"
    echo "DNS records: scripts/mail-dns.sh"
else
    echo "Test inbox:  http://localhost:8025"
fi
