//! Keeps media: from the tarball or from the web, named by their content.

use crate::state::App;
use content::doc::{Media, MediaKind, Variant};
use futures_util::StreamExt;
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{
    io::{BufReader, Cursor, Read},
    net::IpAddr,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::io::AsyncWriteExt;

/// Where the public finds media.
pub const PUBLIC_PATH: &str = "/api/v1/media/";
const WIDTHS: [u32; 3] = [640, 1280, 1920];
const LARGEST: u32 = 2560;

pub fn file_name(src: &str) -> &str {
    src.strip_prefix(PUBLIC_PATH).unwrap_or(src)
}

/// Files are spread over directories by the start of their name.
pub fn disk_path(root: &Path, file: &str) -> PathBuf {
    root.join(file.get(..2).unwrap_or("__")).join(file)
}

pub struct Store<'a> {
    app: &'a App,
}

impl<'a> Store<'a> {
    pub fn new(app: &'a App) -> Self {
        Self { app }
    }

    pub async fn keep_file(&self, path: &Path) -> anyhow::Result<Media> {
        let (root, path) = (self.app.config.media_dir.clone(), path.to_owned());
        let kept = tokio::task::spawn_blocking(move || keep(&root, &path, true)).await??;
        self.record(kept).await
    }

    /// Downloads a medium so that it outlives its original address. If the
    /// address is dead but was downloaded before, that copy is used again.
    pub async fn keep_url(&self, url: &str) -> anyhow::Result<Media> {
        match self.download(url).await {
            Ok(media) => {
                sqlx::query(
                    "INSERT INTO remote_media (url, file) VALUES ($1, $2)
                     ON CONFLICT (url) DO UPDATE SET file = $2, fetched_at = now()",
                )
                .bind(url)
                .bind(key(&media))
                .execute(&self.app.db)
                .await?;
                Ok(media)
            }
            Err(error) => {
                let row = sqlx::query(
                    "SELECT m.info FROM remote_media r JOIN media m USING (file) WHERE r.url = $1",
                )
                .bind(url)
                .fetch_optional(&self.app.db)
                .await?;
                match row {
                    Some(row) => {
                        tracing::warn!(url, %error, "using the copy downloaded earlier");
                        Ok(row.get::<sqlx::types::Json<Media>, _>("info").0)
                    }
                    None => Err(error),
                }
            }
        }
    }

    async fn download(&self, url: &str) -> anyhow::Result<Media> {
        let limit = self.app.config.max_download_bytes;
        let response = self
            .app
            .downloads
            .get(guard(url, self.app.config.allow_private_hosts)?);
        let response = response.send().await.map_err(root_cause)?;
        anyhow::ensure!(
            response.status().is_success(),
            "the server answered {}",
            response.status()
        );
        let temp = tempfile::NamedTempFile::new()?;
        let mut file = tokio::fs::File::from_std(temp.reopen()?);
        let mut size = 0u64;
        let mut body = response.bytes_stream();
        while let Some(chunk) = body.next().await {
            let chunk = chunk.map_err(root_cause)?;
            size += chunk.len() as u64;
            anyhow::ensure!(size <= limit, "it is over {} MB", limit >> 20);
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        let root = self.app.config.media_dir.clone();
        let kept = tokio::task::spawn_blocking(move || keep(&root, temp.path(), false)).await??;
        self.record(kept).await
    }

    async fn record(&self, kept: Kept) -> anyhow::Result<Media> {
        sqlx::query(
            "INSERT INTO media (file, renditions, bytes, info) VALUES ($1, $2, $3, $4)
             ON CONFLICT (file) DO UPDATE SET renditions = $2, bytes = $3, info = $4",
        )
        .bind(&kept.file)
        .bind(&kept.renditions)
        .bind(kept.bytes as i64)
        .bind(sqlx::types::Json(&kept.media))
        .execute(&self.app.db)
        .await?;
        Ok(kept.media)
    }
}

/// The database key of a medium: the original's name, whatever `src` shows.
fn key(media: &Media) -> String {
    let file = file_name(&media.src);
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, ""));
    match stem.split_once('-') {
        // `<hash>-<width>.<ext>` is a rendition; the original's extension
        // follows from its MIME type.
        Some((hash, _)) => format!("{hash}.{}", extension(&media.mime).unwrap_or(ext)),
        None => file.to_owned(),
    }
}

struct Kept {
    file: String,
    renditions: Vec<String>,
    bytes: u64,
    media: Media,
}

fn root_cause(e: reqwest::Error) -> anyhow::Error {
    let mut cause: &dyn std::error::Error = &e;
    while let Some(next) = cause.source() {
        cause = next;
    }
    anyhow::anyhow!("it could not be downloaded ({cause})")
}

fn extension(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/avif" => "avif",
        "image/svg+xml" => "svg",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "video/ogg" => "ogv",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/wav" => "wav",
        "audio/flac" => "flac",
        "audio/mp4" => "m4a",
        "audio/aac" => "aac",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "text/plain" => "txt",
        _ => return None,
    })
}

/// What a file is, judged by its content.
fn sniff(path: &Path) -> std::io::Result<Option<&'static str>> {
    let mut head = Vec::new();
    std::fs::File::open(path)?
        .take(8192)
        .read_to_end(&mut head)?;
    if let Some(kind) = infer::get(&head) {
        return Ok(Some(match kind.mime_type() {
            "audio/m4a" => "audio/mp4",
            "audio/x-wav" => "audio/wav",
            "audio/x-flac" => "audio/flac",
            "video/x-m4v" => "video/mp4",
            other => other,
        }));
    }
    let start = String::from_utf8_lossy(&head);
    if start.contains("<svg")
        && start
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('<')
    {
        return Ok(Some("image/svg+xml"));
    }
    Ok(std::str::from_utf8(&head).is_ok().then_some("text/plain"))
}

fn keep(root: &Path, path: &Path, any_file: bool) -> anyhow::Result<Kept> {
    let mime = sniff(path)?.unwrap_or("application/octet-stream");
    let kind = match mime.split('/').next() {
        Some("image") => MediaKind::Image,
        Some("video") => MediaKind::Video,
        Some("audio") => MediaKind::Audio,
        _ => MediaKind::File,
    };
    let ext = extension(mime);
    if kind == MediaKind::File && !any_file {
        anyhow::bail!("it is not an image, a video or a sound");
    }
    let ext = ext.ok_or_else(|| anyhow::anyhow!("this kind of file ({mime}) is not supported"))?;

    let mut hasher = Sha256::new();
    let mut reader = BufReader::new(std::fs::File::open(path)?);
    let mut buffer = vec![0; 1 << 16];
    let mut bytes = 0;
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        hasher.update(&buffer[..n]);
    }
    let hash: String = hasher
        .finalize()
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    let file = format!("{hash}.{ext}");
    let target = disk_path(root, &file);
    std::fs::create_dir_all(target.parent().unwrap_or(root))?;
    if !target.exists() {
        // Written beside its final name first, so a crash cannot leave half a
        // file. An article may hold the same picture twice, and both arrive at
        // once, so each writes its own.
        static TURN: AtomicU64 = AtomicU64::new(0);
        let turn = TURN.fetch_add(1, Ordering::Relaxed);
        let partial = target.with_extension(format!("{turn}.part"));
        std::fs::copy(path, &partial)?;
        std::fs::rename(&partial, &target)?;
    }

    let mut media = Media {
        kind,
        src: format!("{PUBLIC_PATH}{file}"),
        mime: mime.to_owned(),
        ..Media::default()
    };
    let mut renditions = Vec::new();
    if kind == MediaKind::Image {
        if let Ok(size) = imagesize::size(path) {
            media.width = Some(size.width as u32);
            media.height = Some(size.height as u32);
        }
        if matches!(mime, "image/jpeg" | "image/png" | "image/webp") {
            // A picture that cannot be decoded is still served as it came.
            match render(root, path, &hash, mime == "image/jpeg", &mut media) {
                Ok(names) => renditions = names,
                Err(e) => tracing::warn!(file, error = %e, "no smaller versions of this image"),
            }
        }
    }
    Ok(Kept {
        file,
        renditions,
        bytes,
        media,
    })
}

/// Makes the smaller versions. Encoding again also drops the camera's
/// metadata, such as where a photograph was taken.
fn render(
    root: &Path,
    path: &Path,
    hash: &str,
    photo: bool,
    media: &mut Media,
) -> anyhow::Result<Vec<String>> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    let (width, height) = (image.width(), image.height());
    (media.width, media.height) = (Some(width), Some(height));
    let average = image
        .resize_exact(1, 1, FilterType::Triangle)
        .to_rgb8()
        .get_pixel(0, 0)
        .0;
    media.color = Some(format!(
        "#{:02x}{:02x}{:02x}",
        average[0], average[1], average[2]
    ));

    let opaque = !image.color().has_alpha() || image.to_rgba8().pixels().all(|p| p.0[3] == 255);
    let mut names = Vec::new();
    let full = width.min(LARGEST);
    for w in WIDTHS.into_iter().filter(|w| *w < full).chain([full]) {
        let small;
        let picture = if w == width {
            &image
        } else {
            small = image.resize(w, u32::MAX, FilterType::Lanczos3);
            &small
        };
        let (data, ext) = encode(picture, photo, opaque)?;
        let name = format!("{hash}-{w}.{ext}");
        std::fs::write(disk_path(root, &name), data)?;
        media.variants.push(Variant {
            width: w,
            src: format!("{PUBLIC_PATH}{name}"),
        });
        names.push(name);
    }
    if let Some(largest) = media.variants.last() {
        media.src = largest.src.clone();
    }
    Ok(names)
}

/// Drawings stay lossless while that is reasonable; photographs become JPEG.
fn encode(
    image: &DynamicImage,
    photo: bool,
    opaque: bool,
) -> image::ImageResult<(Vec<u8>, &'static str)> {
    let jpeg = || {
        let mut out = Vec::new();
        JpegEncoder::new_with_quality(&mut out, 82).encode_image(&image.to_rgb8())?;
        image::ImageResult::Ok(out)
    };
    if photo {
        return Ok((jpeg()?, "jpg"));
    }
    let mut lossless = Cursor::new(Vec::new());
    DynamicImage::from(image.to_rgba8()).write_to(&mut lossless, ImageFormat::WebP)?;
    let lossless = lossless.into_inner();
    if opaque {
        let jpeg = jpeg()?;
        if jpeg.len() * 3 < lossless.len() {
            return Ok((jpeg, "jpg"));
        }
    }
    Ok((lossless, "webp"))
}

/// The client that downloads media. It refuses to be sent into the private
/// network, where the database and the login server live.
pub fn client(allow_private: bool) -> reqwest::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (compatible; blog-media-archiver/1.0)")
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > 8 {
                return attempt.error("too many redirects");
            }
            match guard(attempt.url().as_str(), allow_private) {
                Ok(_) => attempt.follow(),
                Err(e) => attempt.error(e.to_string()),
            }
        }));
    if !allow_private {
        builder = builder.dns_resolver(PublicOnly);
    }
    builder.build()
}

/// Checks an address that names its host by number, which no resolver sees.
fn guard(url: &str, allow_private: bool) -> anyhow::Result<url::Url> {
    let url = url::Url::parse(url)?;
    anyhow::ensure!(
        matches!(url.scheme(), "http" | "https"),
        "only http and https are allowed"
    );
    let ip = match url.host() {
        Some(url::Host::Ipv4(ip)) => Some(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => Some(IpAddr::V6(ip)),
        Some(url::Host::Domain(_)) => None,
        None => anyhow::bail!("the address has no host"),
    };
    anyhow::ensure!(
        allow_private || ip.is_none_or(is_public),
        "the address is inside a private network"
    );
    Ok(url)
}

struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<_> = found.filter(|a| is_public(a.ip())).collect();
            if public.is_empty() {
                return Err("the address is inside a private network".into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_documentation()
                || ip.is_multicast()
                || a == 0
                || a >= 240
                || (a == 100 && (64..128).contains(&b))
                || (a == 192 && b == 0)
                || (a == 198 && (18..20).contains(&b)))
        }
        IpAddr::V6(ip) => {
            // Only global unicast, minus the ranges that wrap IPv4 addresses.
            let s = ip.segments();
            (s[0] & 0xe000) == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && s[1] < 0x200)
        }
    }
}

/// Deletes media that no article uses any more.
pub async fn sweep(app: &App) -> anyhow::Result<()> {
    let rows = sqlx::query(
        "DELETE FROM media m
         WHERE NOT EXISTS (SELECT 1 FROM article_media a WHERE a.file = m.file)
         RETURNING file, renditions",
    )
    .fetch_all(&app.db)
    .await?;
    for row in rows {
        let mut files: Vec<String> = row.get("renditions");
        files.push(row.get("file"));
        for file in files {
            let path = disk_path(&app.config.media_dir, &file);
            if let Err(e) = tokio::fs::remove_file(&path).await {
                tracing::warn!(file, error = %e, "could not delete an unused medium");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_are_refused() {
        for bad in [
            "http://127.0.0.1/",
            "http://10.0.0.8/",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://[::ffff:10.0.0.1]/",
            "http://2130706433/",
            "ftp://a.example/",
            "http://[fd00::1]/",
            "http://0.0.0.0/",
        ] {
            assert!(guard(bad, false).is_err(), "{bad}");
        }
        assert!(guard("https://93.184.215.14/a.png", false).is_ok());
    }

    #[test]
    fn images_are_measured_rendered_and_named_by_content() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a");
        DynamicImage::new_rgb8(1500, 300)
            .save_with_format(&source, ImageFormat::Png)
            .unwrap();
        let kept = keep(dir.path(), &source, false).unwrap();
        assert_eq!(
            (kept.media.width, kept.media.height),
            (Some(1500), Some(300))
        );
        assert_eq!(
            kept.media
                .variants
                .iter()
                .map(|v| v.width)
                .collect::<Vec<_>>(),
            [640, 1280, 1500]
        );
        assert_eq!(key(&kept.media), kept.file);
        for name in &kept.renditions {
            assert!(disk_path(dir.path(), name).exists());
        }
        assert_eq!(keep(dir.path(), &source, false).unwrap().file, kept.file);
    }

    #[test]
    fn the_same_picture_can_arrive_twice_at_once() {
        for _ in 0..20 {
            let dir = tempfile::tempdir().unwrap();
            let source = dir.path().join("a");
            std::fs::write(&source, "<svg xmlns='http://www.w3.org/2000/svg'/>").unwrap();
            std::thread::scope(|s| {
                let both = [(); 8].map(|()| s.spawn(|| keep(dir.path(), &source, false)));
                for one in both {
                    one.join().unwrap().unwrap();
                }
            });
        }
    }

    #[test]
    fn a_web_page_is_not_a_medium() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a");
        std::fs::write(&source, "<!doctype html><p>gone").unwrap();
        assert!(keep(dir.path(), &source, false).is_err());
    }
}
