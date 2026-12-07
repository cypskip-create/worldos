-- Ensure a non-superuser application role exists so Row-Level Security (RLS)
-- is strictly enforced at the database layer (PostgreSQL superusers bypass RLS).

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'worldos_app') THEN
        CREATE ROLE worldos_app LOGIN PASSWORD 'worldos_app_dev_password' NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS;
    END IF;
END
$$;

GRANT USAGE ON SCHEMA public TO worldos_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO worldos_app;
ALTER DEFAULT PRIVILEGES IN SCHEMA public GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO worldos_app;
