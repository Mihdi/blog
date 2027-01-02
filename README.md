# Arcanite Thoughts

A blog in which every article is a room, and every room has a door to a smaller
one. Scrolling is falling. The last door opens on the first room.

The name is a text like any other. Change it at `/login` under *Texts*.

## Run it

You need Docker with Compose.

```sh
./start.sh
```

The first run compiles everything, which takes a few minutes. It also writes
`.env` with a random password for each part, and prints the one for signing in.

| Address | What |
| --- | --- |
| http://localhost:8080 | the blog, with five sample articles and a story |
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
drop the tarball, and `samples/` has six to copy from. An uploaded article is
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
* **Keepsakes.** The things from France and Tunisia on the walls are drawn in
  `crates/art/src/keepsakes.rs`, and `kept` in `lib.rs` next to it says which
  wall has which. `cargo run -p art --example keepsakes > keepsakes.html` shows
  them all.
* **An article with its own page.** `scene = "endymion"` in `metadata.toml` gives
  an article the night sky of `samples/6-endymion` instead of the usual corridor.
  The sky follows the paragraphs by number: `STORY` in
  `crates/client/src/endymion.rs` says what happens at which one. A new scene
  needs a name in `crates/content/src/scene.rs`, a page in
  `crates/web/src/pages/scene.rs` and a module in the client.
* **Music.** The tune, the chords and who plays when are in
  `crates/music/src/piece.rs`, the instruments in `voice.rs`. There are no
  recordings. What a creature does and says when it is touched is in
  `crates/client/src/touch.rs` and `sound.rs`.
* **Colours and fonts.** Edit `theme.toml`, then `docker compose restart web`.
  Each colour has a light and a dark value. The site refuses to start with a
  pair that is too faint to read or a font file that does not exist.

## Going online

Everything is set in `.env`. After a change, run `./start.sh` again.

**Real mail.** To run the mail server yourself, see [Your own mail](#your-own-mail).
To send through one you already have, set `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS` (`starttls` or `tls`),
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

**Backups.** Two volumes matter: `db` and `media`. With your own mail server,
`mail` does too: it holds every message.

## Your own mail

`compose.mail.yaml` adds [Stalwart](https://stalw.art), a mail server in one
container. You get a mailbox, `hdi@oueslati.me`, that works in any mail app, and
the contact form writes to it. It is off until you turn it on, because these
things have to be arranged outside Docker first:

1. **A server with port 25 open both ways** and a fixed IPv4 address. Many hosts
   block outgoing port 25; some open it when asked. If yours does not, receiving
   still works, and a relay can do the sending (see below). Open ports 25, 465
   and 993 in its firewall. A connection at home rarely works.
2. **Reverse DNS.** In the host's control panel, set the name of the IP address
   to `mail.oueslati.me`. Without it, Gmail and others refuse your mail.
3. **A certificate** in `deploy/certs/` that covers `oueslati.me` *and*
   `mail.oueslati.me`. After renewing it, run `./start.sh` and
   `docker compose restart nginx`.

Then, in `.env`:

```sh
COMPOSE_FILE=compose.yaml:compose.https.yaml:compose.mail.yaml
```

Run `./start.sh`, which prints the mailbox's password. (If the `MAIL_` settings
are not in your `.env` yet, it adds them.) Then

4. **DNS.** Run `scripts/mail-dns.sh` and enter what it prints where the domain
   is registered. The `MX` record is the one that moves the domain's mail here, so
   if the domain already receives mail elsewhere, that stops. Give
   `mail.oueslati.me` an `A` record only, no `AAAA`.

Send a mail to and from another provider to check. [mail-tester.com](https://www.mail-tester.com)
tells what a sender still gets wrong. The first weeks, some mail from a new
address can land in spam.

**In a mail app:** the user name is the whole address.

| | Server | Port | Security |
| --- | --- | --- | --- |
| Incoming (IMAP) | `mail.oueslati.me` | 993 | SSL/TLS |
| Outgoing (SMTP) | `mail.oueslati.me` | 465 | SSL/TLS |

**More mailboxes, or a new password.** Stalwart's own pages are at
http://localhost:8026/admin, on the server itself only. From your computer, run
`ssh -L 8026:localhost:8026 your-server` first. Sign in as `root` with
`MAIL_ROOT_PASSWORD`, which opens every mailbox too, so guard `.env`.

**Another address.** Set `MAIL_USER` and `MAIL_DOMAIN` before turning it on.
`postmaster@` and `abuse@` arrive in the same mailbox.

**A relay.** Where port 25 stays closed, set `MAIL_RELAY_HOST`, `MAIL_RELAY_PORT`
(587 or 465), `MAIL_RELAY_USERNAME` and `MAIL_RELAY_PASSWORD` (in single quotes)
to those of a sending service, and add what it asks for to the `v=spf1` record.

## How it is built

```
browser ── nginx ─┬─ web        pages, rendered on the server (Rust, axum, maud)
                  ├─ api        REST, tarball import, mail (Rust, axum, sqlx)
                  ├─ keycloak   sign-in
                  └─ grafana ── prometheus
                  db            PostgreSQL, reached by api, keycloak and grafana
mail apps ──────── stalwart     mail, if turned on; api hands it contact messages
```

| Folder | What |
| --- | --- |
| `crates/api` | the back-end |
| `crates/web` | the front-end server, its styles and fonts |
| `crates/client` | WebAssembly for what a server cannot do: falling, music, light, touch |
| `crates/content` | the article format that api and web share |
| `crates/spiral` | the geometry of the doors |
| `crates/sky` | the stars, the camera and the moon of the article about Endymion |
| `crates/ink` | the blood in that article: its scrawl, and how it finds and leaves the letters |
| `crates/music` | the piece that plays in the house, and its instruments |
| `crates/art` | the drawings for articles without a picture, and who lives in them |
| `deploy` | nginx, PostgreSQL, Keycloak, Prometheus, Grafana, the mail server |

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
