-- Grafana may read the anonymous visits and nothing else. The role is made by
-- deploy/postgres/init.sh, so it is missing in tests.
DO $$
BEGIN
    IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'grafana_reader') THEN
        GRANT SELECT ON visits TO grafana_reader;
    END IF;
END
$$;
