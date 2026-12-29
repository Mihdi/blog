#!/bin/sh
# Tells the mail server about the domain, the mailbox and the blog. It can run
# again at any time: it only changes what .env decides. Everything else, such
# as more mailboxes, is done in Stalwart's own pages and left alone here.
#
#   mail-setup       sets the server up
#   mail-setup dns   prints the DNS records the domain needs
set -eu

cli() { stalwart-cli "$@"; }
apply() { cli apply --quiet --stdin; }
# Prints the id of an object, or nothing: find Domain name=example.org
find() { cli query "$1" --where "$2" ${3:+--where "$3"} --fields id --json | jq -r '.id' | head -n 1; }

if [ "${1:-}" = dns ]; then
    # Without the records for services that compose.mail.yaml does not publish,
    # and with each long key on one line, as most DNS pages want it.
    echo "mail.$MAIL_DOMAIN. IN A <the server's IPv4 address>"
    cli get Domain "$(find Domain "name=$MAIL_DOMAIN")" --fields dnsZoneFile --json \
        | jq -r '.dnsZoneFile | gsub("\\(\\s*\""; "\"") | gsub("\"\\s*\\)"; "\"") | gsub("\"\\s+\""; "")' \
        | grep -E '_domainkey\.| MX | "v=spf1|^_dmarc\.|^_smtp\._tls\.|^_(imaps|submissions)\._tcp\.'
    exit
fi

# The domain. The server makes its DKIM keys and would replace them every few
# months, but a new key only works once somebody has put it in DNS. So the keys
# stay for a century (in milliseconds).
jq -nc --arg domain "$MAIL_DOMAIN" --arg host "mail.$MAIL_DOMAIN" '
    { "@type": "upsert", object: "Domain", matchOn: ["name"], value: { domain: {
        name: $domain,
        dkimManagement: { "@type": "Automatic", rotateAfter: 3153600000000 } } } },
    { "@type": "update", object: "SystemSettings", value: {
        defaultHostname: $host, defaultDomainId: "#domain" } }
' | apply
domain=$(find Domain "name=$MAIL_DOMAIN")

# The way in for the blog: a port that compose.mail.yaml does not publish, so
# passwords may cross it without TLS.
jq -nc '
    { "@type": "upsert", object: "NetworkListener", matchOn: ["name"], value: { inside: {
        name: "inside", protocol: "smtp", bind: { "[::]:2525": true }, useTls: false } } },
    { "@type": "update", object: "MtaStageAuth", value: { saslMechanisms: {
        match: {
            "0": { if: "local_port == 2525", then: "[plain, login]" },
            "1": { if: "local_port != 25 && is_tls", then: "[plain, login, oauthbearer, xoauth2]" } },
        else: "false" } } }
' | apply

# Logs go where `docker compose logs` finds them, not into files.
jq -nc '
    { "@type": "reconcile", object: "Tracer", matchOn: ["@type"], value: { console: {
        "@type": "Stdout", level: "info", enable: true, ansi: false } } }
' | apply

# Mail to other servers goes straight to them, or through a relay.
if [ -n "${MAIL_RELAY_HOST:-}" ]; then
    jq -nc '
        { "@type": "upsert", object: "MtaRoute", matchOn: ["name"], value: { relay: {
            "@type": "Relay", name: "relay", protocol: "smtp",
            host: env.MAIL_RELAY_HOST, port: (env.MAIL_RELAY_PORT | tonumber),
            implicitTls: (env.MAIL_RELAY_PORT == "465"),
            auth: (if env.MAIL_RELAY_USERNAME == "" then { "@type": "None" } else {
                "@type": "Basic", username: env.MAIL_RELAY_USERNAME,
                secret: { "@type": "Value", secret: env.MAIL_RELAY_PASSWORD } } end) } } }
    ' | apply
    route=relay
else
    route=mx
fi
jq -nc --arg route "'$route'" '
    { "@type": "update", object: "MtaOutboundStrategy", value: { route: {
        match: { "0": { if: "is_local_domain(rcpt_domain)", then: "'\''local'\''" } },
        else: $route } } }
' | apply

# The mailbox. Its password is only set once, so changing it later in a mail
# app or in Stalwart's pages holds.
if [ -z "$(find Account "name=$MAIL_USER" "domainId=$domain")" ]; then
    jq -nc --arg domain "$domain" '
        { "@type": "create", object: "Account", value: { owner: {
            "@type": "User", name: env.MAIL_USER, domainId: $domain,
            credentials: { "0": { "@type": "Password", secret: env.MAIL_PASSWORD } },
            aliases: (["postmaster", "abuse"] | map({ name: ., domainId: $domain, enable: true })
                | to_entries | map({ key: (.key | tostring), value }) | from_entries) } } }
    ' | apply
fi

# The account the contact form writes from.
jq -nc --arg domain "$domain" '
    { "@type": "upsert", object: "Account", matchOn: ["name", "domainId"], value: { blog: {
        "@type": "User", name: "blog", domainId: $domain, description: "The contact form",
        credentials: { "0": { "@type": "Password", secret: env.BLOG_PASSWORD } } } } }
' | apply

# The same certificate as the website. Without one the server makes its own,
# which mail apps warn about.
if [ -f /certs/fullchain.pem ] && [ -f /certs/privkey.pem ]; then
    jq -nc --arg host "mail.$MAIL_DOMAIN" --rawfile cert /certs/fullchain.pem --rawfile key /certs/privkey.pem '
        { "@type": "destroy", object: "Certificate", value: { subjectAlternativeNames: $host } },
        { "@type": "create", object: "Certificate", value: { site: {
            certificate: { "@type": "Text", value: $cert },
            privateKey: { "@type": "Text", secret: $key } } } }
    ' | apply
else
    echo "No certificate in deploy/certs, so mail apps will warn about this server."
fi
