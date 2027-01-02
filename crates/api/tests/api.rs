//! Drives the whole API over HTTP against a real PostgreSQL.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use base64::{
    Engine,
    prelude::{BASE64_STANDARD as STANDARD, BASE64_URL_SAFE_NO_PAD as URL_SAFE_NO_PAD},
};
use blog_api::{
    config::{Auth, Config, Mail, Tls},
    mail, routes, seed,
    state::App,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{io::Write, sync::LazyLock};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

const PNG: &[u8] = include_bytes!("dot.png");

/// A signing key made for this run, and what Keycloak would publish about it.
static KEY: LazyLock<(EncodingKey, Value)> = LazyLock::new(|| {
    use aws_lc_rs::{encoding::AsDer, rsa::KeySize, signature::KeyPair, signature::RsaKeyPair};
    let pair = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
    let der = AsDer::<aws_lc_rs::encoding::Pkcs8V1Der>::as_der(&pair).unwrap();
    let pem = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        STANDARD.encode(der.as_ref())
    );
    let public = pair.public_key();
    let part = |bytes: &[u8]| URL_SAFE_NO_PAD.encode(bytes);
    let jwks = json!({"keys": [{
        "kid": "test", "kty": "RSA", "alg": "RS256", "use": "sig",
        "n": part(public.modulus().big_endian_without_leading_zero()),
        "e": part(public.exponent().big_endian_without_leading_zero()),
    }]});
    (EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap(), jwks)
});

struct World {
    router: Router,
    app: App,
    web: MockServer,
    token: String,
    _media: TempDir,
}

fn token(issuer: &str, audience: &str, role: &str, lifetime: i64) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("test".into());
    let claims = json!({
        "iss": issuer, "aud": audience, "exp": chrono::Utc::now().timestamp() + lifetime,
        "realm_access": { "roles": [role] }
    });
    encode(&header, &claims, &KEY.0).unwrap()
}

async fn world(db: PgPool) -> World {
    let web = MockServer::start().await;
    Mock::given(path("/certs"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&KEY.1))
        .mount(&web)
        .await;
    Mock::given(path("/far.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(PNG))
        .up_to_n_times(1)
        .mount(&web)
        .await;
    let media = tempfile::tempdir().unwrap();
    let config = Config {
        addr: "127.0.0.1:0".parse().unwrap(),
        metrics_addr: "127.0.0.1:0".parse().unwrap(),
        database_url: String::new(),
        media_dir: media.path().into(),
        max_upload_bytes: 1 << 20,
        max_download_bytes: 1 << 20,
        allow_private_hosts: true,
        seed_dir: None,
        auth: Auth {
            issuer: "https://login.example/realms/blog".into(),
            jwks_url: format!("{}/certs", web.uri()),
            audience: "blog-api".into(),
            role: "blog-admin".into(),
        },
        mail: Mail {
            host: "127.0.0.1".into(),
            port: 1,
            tls: Tls::None,
            username: None,
            password: None,
            from: "Blog <blog@example.org>".into(),
            to: "owner@example.org".into(),
        },
    };
    let app = App::with_db(config, db).unwrap();
    World {
        router: routes::router(app.clone()),
        token: token(
            "https://login.example/realms/blog",
            "blog-api",
            "blog-admin",
            60,
        ),
        app,
        web,
        _media: media,
    }
}

impl World {
    async fn send(
        &self,
        method: &str,
        uri: &str,
        token: &str,
        body: Vec<u8>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(uri);
        if !token.is_empty() {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if body.first() == Some(&b'{') || body.first() == Some(&b'[') {
            request = request.header("content-type", "application/json");
        }
        let request = request
            .header("user-agent", "Firefox")
            .body(Body::from(body))
            .unwrap();
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn get(&self, uri: &str) -> (StatusCode, Value) {
        self.send("GET", uri, "", Vec::new()).await
    }

    async fn admin(
        &self,
        method: &str,
        uri: &str,
        body: impl Into<Vec<u8>>,
    ) -> (StatusCode, Value) {
        self.send(method, uri, &self.token, body.into()).await
    }

    async fn publish(&self, tar: Vec<u8>) -> Value {
        let (status, made) = self.admin("POST", "/api/v1/admin/articles", tar).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let id = made["id"].as_str().unwrap();
        let uri = format!("/api/v1/admin/articles/{id}");
        let (status, _) = self.admin("PATCH", &uri, r#"{"published":true}"#).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        made
    }
}

fn tarball(files: &[(&str, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    for (name, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        tar.append_data(&mut header, format!("post/{name}"), *data)
            .unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn simple(title: &str, tags: &str) -> Vec<u8> {
    let meta = format!("title = \"{title}\"\ndescription = \"d\"\ntags = [{tags}]");
    tarball(&[("metadata.toml", meta.as_bytes()), ("en.md", b"Some text.")])
}

#[sqlx::test]
async fn an_article_from_tarball_to_reader(db: PgPool) {
    let w = world(db).await;
    let meta = r#"
        tags = ["Logic"]
        image = "img/dot.png"
        [title]
        en = "Eternal Braids"
        fr = "Tresses éternelles"
        [description]
        en = "On braids"
        fr = "Des tresses"
    "#;
    let en = format!(
        "# Eternal Braids\n\n![near](img/dot.png)\n\n![far]({}/far.png)\n",
        w.web.uri()
    );
    let tar = tarball(&[
        ("metadata.toml", meta.as_bytes()),
        ("post.en.md", en.as_bytes()),
        ("post.fr.md", "Des chevaux galopent.".as_bytes()),
        ("img/dot.png", PNG),
    ]);

    let (status, made) = w.admin("POST", "/api/v1/admin/articles", tar.clone()).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["langs"], json!(["en", "fr"]));

    // A draft is invisible, except to the admin.
    let uri = "/api/v1/articles/eternal-braids?lang=en";
    assert_eq!(w.get(uri).await.0, StatusCode::NOT_FOUND);
    assert_eq!(w.get("/api/v1/articles").await.1["total"], 0);
    let draft = "/api/v1/admin/drafts/eternal-braids";
    assert_eq!(w.get(draft).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(w.admin("GET", draft, "").await.0, StatusCode::OK);

    let id = made["id"].as_str().unwrap().to_owned();
    let admin_uri = format!("/api/v1/admin/articles/{id}");
    w.admin("PATCH", &admin_uri, r#"{"published":true}"#).await;
    let (status, article) = w.get(uri).await;
    assert_eq!(status, StatusCode::OK);
    let blocks = article["doc"]["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), 2, "the title is not repeated: {blocks:?}");
    for block in blocks {
        let src = block["media"]["src"].as_str().unwrap();
        assert!(
            src.starts_with("/api/v1/media/"),
            "{src} is served from elsewhere"
        );
        assert_eq!(w.get(src).await.0, StatusCode::OK);
    }

    // The French reader gets French, the Spanish one the original.
    assert_eq!(
        w.get("/api/v1/articles/eternal-braids?lang=fr").await.1["title"],
        "Tresses éternelles"
    );
    assert_eq!(
        w.get("/api/v1/articles/eternal-braids?lang=es").await.1["lang"],
        "en"
    );

    // Search: stems, accents, other languages, parts of words, typing mistakes.
    for (q, total) in [
        ("cheval", 1),
        ("eternelles", 1),
        ("brai", 1),
        ("eternl", 1),
        ("zebra", 0),
    ] {
        assert_eq!(
            w.get(&format!("/api/v1/articles?q={q}")).await.1["total"],
            total,
            "{q}"
        );
    }
    assert_eq!(w.get("/api/v1/articles?tag=logic").await.1["total"], 1);
    assert_eq!(w.get("/api/v1/articles?tag=music").await.1["total"], 0);

    // An update keeps the creation date and the address, and moves the other
    // date. The remote picture is gone by now (the mock answers once).
    let (status, updated) = w.admin("PUT", &admin_uri, tar).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["revision"], 2);
    let (_, after) = w.get(uri).await;
    assert_eq!(after["created_at"], article["created_at"]);
    assert!(after["updated_at"].as_str() > article["updated_at"].as_str());

    // Deleting removes the files too.
    assert_eq!(
        w.admin("DELETE", &admin_uri, "").await.0,
        StatusCode::NO_CONTENT
    );
    let src = blocks[0]["media"]["src"].as_str().unwrap();
    assert_eq!(w.get(src).await.0, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn bad_tarballs_are_explained_and_leave_nothing(db: PgPool) {
    let w = world(db).await;
    let post = |tar| w.admin("POST", "/api/v1/admin/articles", tar);
    let dead = format!("![x](gone.png) ![y]({}/404.png)", w.web.uri());
    let (status, body) = post(tarball(&[
        ("metadata.toml", b"title='x'"),
        ("en.md", dead.as_bytes()),
    ]))
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["details"].as_array().unwrap().len(), 2, "{body}");
    assert_eq!(
        post(b"not a tarball".to_vec()).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        post(tarball(&[("en.md", b"x")])).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (_, list) = w.admin("GET", "/api/v1/admin/articles", "").await;
    assert_eq!(list, json!([]));

    w.publish(simple("Same", "")).await;
    assert_eq!(post(simple("Same", "")).await.0, StatusCode::CONFLICT);
}

#[sqlx::test]
async fn pages_and_the_strange_loop(db: PgPool) {
    let w = world(db).await;
    for n in 1..=5 {
        w.publish(simple(
            &format!("Room {n}"),
            if n == 3 { "\"odd\"" } else { "" },
        ))
        .await;
    }
    let (_, page) = w.get("/api/v1/articles?per_page=2&page=2").await;
    assert_eq!(
        (page["total"].as_i64(), page["items"][0]["title"].as_str()),
        (Some(5), Some("Room 3"))
    );
    let next = |slug: &'static str| {
        let w = &w;
        async move { w.get(&format!("/api/v1/articles/{slug}")).await.1["next"]["slug"].clone() }
    };
    assert_eq!(next("room-5").await, "room-4");
    assert_eq!(
        next("room-1").await,
        "room-5",
        "the oldest leads back to the newest"
    );
    assert_eq!(
        w.get("/api/v1/tags").await.1,
        json!([{"tag": "odd", "count": 1}])
    );
}

#[sqlx::test]
async fn only_the_right_token_opens_the_door(db: PgPool) {
    let w = world(db).await;
    let issuer = "https://login.example/realms/blog";
    let uri = "/api/v1/admin/articles";
    for (token, status) in [
        (String::new(), StatusCode::UNAUTHORIZED),
        ("nonsense".into(), StatusCode::UNAUTHORIZED),
        (
            token(issuer, "blog-api", "blog-admin", -60),
            StatusCode::UNAUTHORIZED,
        ),
        (
            token("https://evil.example", "blog-api", "blog-admin", 60),
            StatusCode::UNAUTHORIZED,
        ),
        (
            token(issuer, "account", "blog-admin", 60),
            StatusCode::UNAUTHORIZED,
        ),
        (
            token(issuer, "blog-api", "reader", 60),
            StatusCode::FORBIDDEN,
        ),
        (w.token.clone(), StatusCode::OK),
    ] {
        assert_eq!(w.send("GET", uri, &token, Vec::new()).await.0, status);
    }
    for (method, uri) in [
        ("POST", "/api/v1/admin/articles"),
        (
            "PUT",
            "/api/v1/admin/articles/6f0f2f0e-0000-4000-8000-000000000000",
        ),
        (
            "DELETE",
            "/api/v1/admin/articles/6f0f2f0e-0000-4000-8000-000000000000",
        ),
        ("GET", "/api/v1/admin/strings"),
        ("PUT", "/api/v1/admin/strings"),
    ] {
        assert_eq!(
            w.send(method, uri, "", Vec::new()).await.0,
            StatusCode::UNAUTHORIZED,
            "{uri}"
        );
    }
}

#[sqlx::test]
async fn texts_can_be_changed_and_put_back(db: PgPool) {
    let w = world(db).await;
    w.publish(simple("A", "\"logic\"")).await;
    let uri = "/api/v1/admin/strings";
    let original = w.get("/api/v1/strings/fr").await.1["site.name"].clone();
    let change = json!([
        {"key": "site.name", "lang": "fr", "value": "Ma maison"},
        {"key": "tag.logic", "lang": "fr", "value": "logique"},
    ]);
    assert_eq!(
        w.admin("PUT", uri, change.to_string()).await.0,
        StatusCode::NO_CONTENT
    );
    let (_, fr) = w.get("/api/v1/strings/fr").await;
    assert_eq!(
        (&fr["site.name"], &fr["tag.logic"]),
        (&json!("Ma maison"), &json!("logique"))
    );
    assert_eq!(w.get("/api/v1/strings/en").await.1["site.name"], original);

    let back = json!([{"key": "site.name", "lang": "fr", "value": null}]);
    w.admin("PUT", uri, back.to_string()).await;
    assert_eq!(w.get("/api/v1/strings/fr").await.1["site.name"], original);
    let unknown = json!([{"key": "no.such", "lang": "fr", "value": "x"}]);
    assert_eq!(
        w.admin("PUT", uri, unknown.to_string()).await.0,
        StatusCode::BAD_REQUEST
    );
}

/// Just enough of an SMTP server to catch one mail.
async fn one_mail() -> (u16, tokio::task::JoinHandle<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mail = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (read, mut write) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"220 hi\r\n").await.unwrap();
        let (mut mail, mut in_data) = (String::new(), false);
        while let Some(line) = lines.next_line().await.unwrap() {
            mail.push_str(&line);
            mail.push('\n');
            let answer: &[u8] = match line.as_str() {
                "." => {
                    write.write_all(b"250 kept\r\n").await.unwrap();
                    break;
                }
                _ if in_data => continue,
                "DATA" => {
                    in_data = true;
                    b"354 go on\r\n"
                }
                _ => b"250 ok\r\n",
            };
            write.write_all(answer).await.unwrap();
        }
        mail
    });
    (port, mail)
}

#[sqlx::test]
async fn contact_messages_become_mail(db: PgPool) {
    let w = world(db.clone()).await;
    let (port, mail) = one_mail().await;
    let mut config = w.app.config.clone();
    config.mail.port = port;
    let app = App::with_db(config, db.clone()).unwrap();
    tokio::spawn(mail::deliver_forever(app.clone()));

    let send = async |body: Value| {
        let request = Request::post("/api/v1/contact")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        routes::router(app.clone())
            .oneshot(request)
            .await
            .unwrap()
            .status()
    };
    let good = json!({"name": "Ada", "email": "ada@example.org", "message": "Hello <b>you</b>"});
    let but = |key: &str, value: &str| {
        let mut copy = good.clone();
        copy[key] = json!(value);
        copy
    };
    assert_eq!(send(but("email", "nope")).await, StatusCode::BAD_REQUEST);
    assert_eq!(
        send(but("message", "a\u{0}b")).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        send(but("name", "a\nBcc: x@y.z")).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        send(but("website", "http://spam")).await,
        StatusCode::ACCEPTED
    );
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM contact_messages")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(kept, 0, "refused messages and robots are not kept");

    assert_eq!(send(good.clone()).await, StatusCode::ACCEPTED);
    let mail = mail.await.unwrap();
    assert!(mail.contains("RCPT TO:<owner@example.org>"), "{mail}");
    assert!(mail.contains("Reply-To: Ada <ada@example.org>"), "{mail}");
    assert!(
        mail.contains("Hello <b>you</b>") && mail.contains("text/plain"),
        "{mail}"
    );
    for _ in 0..4 {
        assert_eq!(send(good.clone()).await, StatusCode::ACCEPTED);
    }
    assert_eq!(send(good).await, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn visits_are_counted_without_names(db: PgPool) {
    let w = world(db.clone()).await;
    w.publish(simple("Seen", "")).await;
    let event = |slug: &str| {
        json!({"kind": "view", "page": "article", "slug": slug, "lang": "en", "width": 390})
            .to_string()
            .into_bytes()
    };
    for slug in ["seen", "seen", "invented"] {
        let (status, _) = w.send("POST", "/api/v1/events", "", event(slug)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT device, visitor FROM visits")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], rows[1]);
    assert_eq!(rows[0].0, "phone");
}

#[sqlx::test]
async fn samples_come_once(db: PgPool) {
    let w = world(db).await;
    let dir = tempfile::tempdir().unwrap();
    std::fs::File::create(dir.path().join("a.tar.gz"))
        .unwrap()
        .write_all(&simple("S", ""))
        .unwrap();
    seed::seed(&w.app, dir.path().into()).await.unwrap();
    let (_, list) = w.admin("GET", "/api/v1/admin/articles", "").await;
    assert_eq!(list[0]["published"], true);
    let id = list[0]["id"].as_str().unwrap();
    w.admin("DELETE", &format!("/api/v1/admin/articles/{id}"), "")
        .await;
    seed::seed(&w.app, dir.path().into()).await.unwrap();
    assert_eq!(w.get("/api/v1/articles").await.1["total"], 0);
}

#[sqlx::test]
async fn an_article_can_have_a_page_of_its_own(db: PgPool) {
    let w = world(db).await;
    let with = |line: &str| {
        let meta = format!("title = \"Night\"\ndescription = \"d\"\n{line}");
        tarball(&[("metadata.toml", meta.as_bytes()), ("en.md", b"Dark.")])
    };
    let made = w.publish(with("scene = \"endymion\"")).await;
    assert_eq!(made["warnings"], json!([]));
    assert_eq!(w.get("/api/v1/articles/night").await.1["scene"], "endymion");
    assert_eq!(
        w.get("/api/v1/articles").await.1["items"][0]["scene"],
        "endymion"
    );

    // A name nobody knows changes nothing but is mentioned.
    let uri = format!("/api/v1/admin/articles/{}", made["id"].as_str().unwrap());
    let (_, made) = w.admin("PUT", &uri, with("scene = \"opera\"")).await;
    assert!(made["warnings"][0].as_str().unwrap().contains("opera"));
    assert_eq!(
        w.get("/api/v1/articles/night").await.1["scene"],
        Value::Null
    );
}
