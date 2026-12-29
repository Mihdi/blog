# Mise en abyme

A blog in which every article is a room, and every room has a door to a smaller
one. Scrolling is falling. The last door opens on the first room.

"Mise en abyme" is a working title. Change it at `/login` under *Texts*.

## Run it

You need Docker with Compose.

```sh
./start.sh
```

The first run compiles everything, which takes a few minutes. It also writes
`.env` with a random password for each part, and prints the one for signing in.

| Address | What |
| --- | --- |
| http://localhost:8080 | the blog, with five sample articles |
| http://localhost:8080/login | the way in for the admin, linked from nowhere |
| http://localhost:8080/grafana/ | numbers: readers and machinery (same sign-in) |
| http://localhost:8025 | the test inbox, where contact messages land for now |

To stop it, run `docker compose down`. Adding `-v` also deletes all articles.

## Write an article

An article is a folder packed as a tarball (`.tar`, `.tar.gz` or `.tar.zst`):

```
strange-loops.tar.gz
└── strange-loops/
    ├── metadata.toml
    ├── en.md            one Markdown file per language: en, fr, es, ar, aeb
    ├── fr.md
    └── media/loop.png   anything the Markdown refers to, by relative path
```

`/admin` shows the exact format of `metadata.toml` next to the place where you
drop the tarball, and `samples/` has five to copy from. An uploaded article is
private until you press *Publish*. Dropping a new tarball on an existing
article replaces it and changes its modification date, not its creation date.

Markdown is written as in Typora: maths, tables, footnotes, task lists, alerts,
highlights, sub- and superscript, `[toc]`, emoji and Mermaid diagrams. A YouTube
link becomes a player. Any other picture, sound or film from the web is
downloaded once, when you upload, and then served from here.

## Make it yours

* **Words.** Every text of the site, in all five languages, can be changed in
  the browser under *Texts*, including the "About me" page, which holds
  placeholder text for now. The originals are in `locales/strings.toml`.
* **Creatures.** Each is a few loose squares, drawn in characters in
  `crates/art/src/beings.rs`. `crates/web/assets/css/80-life.css` and
  `crates/client/src/guest.rs` give them their habits. Remove the style sheet
  and the house is empty again.
* **Music.** The tune, the chords and who plays when are in
  `crates/music/src/piece.rs`, the instruments in `voice.rs`. There are no
  recordings. What a creature does and says when it is touched is in
  `crates/client/src/touch.rs` and `sound.rs`.
* **Colours and fonts.** Edit `theme.toml`, then `docker compose restart web`.
  Each colour has a light and a dark value. The site refuses to start with a
  pair that is too faint to read or a font file that does not exist.

## Going online

Everything is set in `.env`. After a change, run `./start.sh` again.

**Real mail.** Set `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS` (`starttls` or `tls`),
`SMTP_USERNAME`, `SMTP_PASSWORD` (in single quotes) and `MAIL_FROM`. `CONTACT_TO` is who receives
the messages.

**Your domain, with HTTPS.** Best done before the first start, because
Keycloak learns the address when the site is first made:

```sh
COMPOSE_FILE=compose.yaml:compose.https.yaml
PUBLIC_URL=https://your.domain
HTTP_PORT=80
```

Put the certificate in `deploy/certs/` as `fullchain.pem` and `privkey.pem`.
If something in front already does HTTPS, leave out `COMPOSE_FILE` and uncomment
the two lines about it in `deploy/nginx/http.conf`.

To change the address later, run this after `./start.sh`:

```sh
scripts/move.sh
```

**Backups.** Two volumes matter: `db` and `media`.

## How it is built

```
browser ── nginx ─┬─ web        pages, rendered on the server (Rust, axum, maud)
                  ├─ api        REST, tarball import, mail (Rust, axum, sqlx)
                  ├─ keycloak   sign-in
                  └─ grafana ── prometheus
                  db            PostgreSQL, reached by api, keycloak and grafana
```

| Folder | What |
| --- | --- |
| `crates/api` | the back-end |
| `crates/web` | the front-end server, its styles and fonts |
| `crates/client` | WebAssembly for what a server cannot do: falling, music, light, touch |
| `crates/content` | the article format that api and web share |
| `crates/spiral` | the geometry of the doors |
| `crates/music` | the piece that plays in the house, and its instruments |
| `crates/art` | the drawings for articles without a picture, and who lives in them |
| `deploy` | nginx, PostgreSQL, Keycloak, Prometheus, Grafana |

The back-end turns Markdown into a tree of typed blocks at upload. The
front-end only ever receives that tree, never Markdown or tarballs. No crate of
this repository uses `unsafe`, except what `wasm-bindgen` generates.

### API

Everything is under `/api/v1`.

| | |
| --- | --- |
| `GET /articles?lang=&q=&tag=&page=&per_page=` | published articles |
| `GET /articles/{slug}?lang=` | one article |
| `GET /tags`, `/strings/{lang}`, `/pages/about?lang=` | |
| `GET /media/{file}` | pictures, sound and film, with ranges |
| `POST /contact` | `{name, email, message}` |
| `GET, POST /admin/articles` | list, or create from a tarball in the body |
| `PUT, PATCH, DELETE /admin/articles/{id}` | update from a tarball, publish or hide, delete |
| `GET, PUT /admin/strings` | the texts |

`/admin` needs a Keycloak token for the audience `blog-api` with the role
`blog-admin`.

### Develop

```sh
scripts/assets.sh      # styles and WebAssembly; needs wasm-bindgen-cli 0.2.131
DATABASE_URL=postgres://… cargo test
cargo clippy --all-targets
scripts/dashboards.py  # rewrites the Grafana dashboards
```

The API tests need a PostgreSQL server where they may create databases.
