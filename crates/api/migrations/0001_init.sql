CREATE EXTENSION IF NOT EXISTS unaccent;
CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TABLE articles (
    id           uuid PRIMARY KEY,
    seq          bigint GENERATED ALWAYS AS IDENTITY,
    slug         text NOT NULL UNIQUE,
    default_lang text NOT NULL,
    tags         text[] NOT NULL DEFAULT '{}',
    cover        jsonb,
    revision     integer NOT NULL DEFAULT 1,
    published_at timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX articles_by_age ON articles (created_at DESC, seq DESC);
CREATE INDEX articles_by_tag ON articles USING gin (tags);

CREATE TABLE article_translations (
    article_id      uuid NOT NULL REFERENCES articles ON DELETE CASCADE,
    lang            text NOT NULL,
    title           text NOT NULL,
    description     text NOT NULL,
    doc             jsonb NOT NULL,
    reading_minutes integer NOT NULL,
    -- Title, description and tags, without accents or capitals.
    folded          text NOT NULL,
    search          tsvector NOT NULL,
    PRIMARY KEY (article_id, lang)
);
CREATE INDEX translations_search ON article_translations USING gin (search);
CREATE INDEX translations_folded ON article_translations USING gin (folded gin_trgm_ops);

CREATE TABLE media (
    file       text PRIMARY KEY,
    renditions text[] NOT NULL DEFAULT '{}',
    bytes      bigint NOT NULL,
    info       jsonb NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE article_media (
    article_id uuid NOT NULL REFERENCES articles ON DELETE CASCADE,
    file       text NOT NULL REFERENCES media,
    PRIMARY KEY (article_id, file)
);

-- What was downloaded from where, so an update survives a link that died since.
CREATE TABLE remote_media (
    url        text PRIMARY KEY,
    file       text NOT NULL REFERENCES media ON DELETE CASCADE,
    fetched_at timestamptz NOT NULL DEFAULT now()
);

-- Texts changed in the admin. The defaults live in locales/strings.toml.
CREATE TABLE strings (
    key        text NOT NULL,
    lang       text NOT NULL,
    value      text NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (key, lang)
);

CREATE TABLE contact_messages (
    id         uuid PRIMARY KEY,
    name       text NOT NULL,
    email      text NOT NULL,
    body       text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    sent_at    timestamptz,
    attempts   integer NOT NULL DEFAULT 0,
    next_try   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX contact_unsent ON contact_messages (next_try) WHERE sent_at IS NULL;

-- Anonymous visits, for Grafana. `visitor` is a hash salted with a secret that
-- is thrown away every night, so nobody can be followed from one day to the next.
CREATE TABLE visits (
    at       timestamptz NOT NULL DEFAULT now(),
    kind     text NOT NULL,
    page     text NOT NULL,
    slug     text,
    lang     text NOT NULL,
    device   text NOT NULL,
    referrer text,
    visitor  text NOT NULL,
    depth    smallint,
    seconds  integer
);
CREATE INDEX visits_at ON visits USING brin (at);

CREATE TABLE daily_salt (
    day  date PRIMARY KEY,
    salt uuid NOT NULL
);
