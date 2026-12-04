CREATE SCHEMA feature_resty;
CREATE ROLE feature_resty LOGIN PASSWORD 'feature_resty';
ALTER SCHEMA feature_resty OWNER TO feature_resty;
SET ROLE feature_resty;
SET search_path TO feature_resty, public;
CREATE TABLE kv (id text PRIMARY KEY, value text NOT NULL);
CREATE TABLE queue (id text PRIMARY KEY, state text NOT NULL DEFAULT 'ready');
CREATE TABLE queue_result (id text PRIMARY KEY);
CREATE TABLE cron_result (scheduled timestamptz NOT NULL, ran timestamptz NOT NULL DEFAULT clock_timestamp());
