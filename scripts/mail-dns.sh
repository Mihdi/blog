#!/bin/sh
# Prints the DNS records that the mail server needs at your domain's registrar.
set -eu
cd "$(dirname "$0")/.."
docker compose run --rm mail-setup mail-setup dns
