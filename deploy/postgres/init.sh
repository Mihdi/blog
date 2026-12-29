#!/bin/sh
# Runs once, when the database is first made.
set -eu
psql -v ON_ERROR_STOP=1 --username "$POSTGRES_USER" --dbname "$POSTGRES_DB" \
    -v keycloak="$KEYCLOAK_DB_PASSWORD" -v reader="$READER_DB_PASSWORD" <<'SQL'
CREATE ROLE keycloak LOGIN PASSWORD :'keycloak';
CREATE DATABASE keycloak OWNER keycloak;
-- Grafana and the Prometheus exporter. It sees statistics and, once the API
-- has made it, the table of anonymous visits.
CREATE ROLE grafana_reader LOGIN PASSWORD :'reader';
GRANT pg_monitor TO grafana_reader;
SQL
