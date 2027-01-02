use super::{Visit, icons};
use crate::{
    render::raw,
    security::{BOOT, SPECULATION},
};
use content::{Lang, Scene};
use maud::{DOCTYPE, Html as Markup, html};

/// Everything around a page's own content.
pub struct Frame<'a> {
    pub visit: &'a Visit,
    /// Where in the house this is: `home`, `article`, `about`, `contact`...
    pub place: &'a str,
    pub title: String,
    pub description: String,
    pub tone: usize,
    /// The same page in the other languages: the path after the language.
    /// `None` when there is no such thing.
    pub twin: Option<String>,
    pub langs: Vec<Lang>,
    pub image: Option<String>,
    pub index: bool,
    pub slug: Option<&'a str>,
    /// The page an article has to itself.
    pub scene: Option<Scene>,
}

impl<'a> Frame<'a> {
    pub fn new(visit: &'a Visit, place: &'a str, title: &str) -> Frame<'a> {
        Frame {
            visit,
            place,
            title: title.to_owned(),
            description: visit.t.get("site.description").to_owned(),
            tone: 0,
            twin: None,
            langs: Lang::ALL.to_vec(),
            image: None,
            index: true,
            slug: None,
            scene: None,
        }
    }

    pub fn wrap(self, content: Markup) -> Markup {
        let Visit {
            app,
            t,
            path,
            light,
            ..
        } = self.visit;
        let lang = t.lang;
        let look = app.theme.look();
        let site = t.get("site.name");
        let title = if self.title == site {
            self.title.clone()
        } else {
            format!("{} · {site}", self.title)
        };
        let public = &app.config.public_url;
        let v = &app.version;
        let href = |l: Lang| match &self.twin {
            Some(rest) => format!("/{l}{rest}"),
            None => format!("/{l}"),
        };
        let public_page = matches!(self.place, "home" | "article" | "about" | "contact");
        html! {
            (DOCTYPE)
            html lang=(lang.html()) dir=(lang.dir()) data-theme=[light] data-place=(self.place)
                data-tone=(self.tone) data-slug=[self.slug] data-lang=(lang.code())
                data-scene=[self.scene.map(Scene::name)] {
                head {
                    meta charset="utf-8";
                    meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover";
                    title { (title) }
                    meta name="description" content=(self.description);
                    @if !self.index { meta name="robots" content="noindex"; }
                    meta name="color-scheme" content="light dark";
                    meta name="theme-color" content=(look.browser.0) media="(prefers-color-scheme: light)";
                    meta name="theme-color" content=(look.browser.1) media="(prefers-color-scheme: dark)";
                    link rel="icon" href="/favicon.svg" type="image/svg+xml";
                    @if lang != Lang::Ar {
                        @for file in &look.preload {
                            link rel="preload" as="font" type="font/woff2" crossorigin
                                href=(format!("/assets/fonts/{file}"));
                        }
                    }
                    link rel="stylesheet" href=(format!("/theme.css?v={}", look.version));
                    link rel="stylesheet" href=(format!("/assets/site.css?v={v}"));
                    script { (raw(BOOT)) }
                    script type="module" src=(format!("/assets/client/start.js?v={v}")) {}
                    @if self.index && public_page {
                        link rel="canonical" href=(format!("{public}{path}"));
                        @if self.twin.is_some() {
                            @for l in &self.langs {
                                link rel="alternate" hreflang=(l.html()) href=(format!("{public}{}", href(*l)));
                            }
                        }
                        link rel="alternate" type="application/atom+xml" title=(site)
                            href=(format!("/{lang}/feed.xml"));
                        meta property="og:site_name" content=(site);
                        meta property="og:title" content=(self.title);
                        meta property="og:description" content=(self.description);
                        meta property="og:type" content=(if self.place == "article" { "article" } else { "website" });
                        meta property="og:url" content=(format!("{public}{path}"));
                        @if let Some(image) = &self.image {
                            meta property="og:image" content=(format!("{public}{image}"));
                            meta name="twitter:card" content="summary_large_image";
                        }
                    }
                    @if public_page {
                        script type="speculationrules" { (raw(SPECULATION)) }
                    }
                }
                body {
                    a.skip href="#main" { (t.get("nav.skip")) }
                    div.lamp aria-hidden="true" { @for _ in 0..2 { i.flutter { (raw(art::portrait(art::SPARK))) } } }
                    @if self.place != "admin" { (icons::stray()) }
                    header.walls {
                        a.wall.north href=(format!("/{lang}")) aria-current=[(self.place == "home").then_some("page")]
                            title=(t.get("nav.house_hint")) {
                            span { (t.get("nav.house")) }
                        }
                        nav aria-label=(t.get("nav.label")) {
                            a.wall.east href=(format!("/{lang}/about"))
                                aria-current=[(self.place == "about").then_some("page")] {
                                span { (t.get("nav.about")) }
                            }
                            a.wall.south href=(format!("/{lang}/contact"))
                                aria-current=[(self.place == "contact").then_some("page")] {
                                span { (t.get("nav.contact")) }
                            }
                        }
                        div.switches {
                            details.tongues {
                                summary aria-label=(t.get("nav.language")) { (short(lang)) }
                                ul {
                                    @for l in Lang::ALL {
                                        li {
                                            a href=(href(l)) lang=(l.html()) hreflang=(l.html())
                                                aria-current=[(l == lang).then_some("true")]
                                                class=[(!self.langs.contains(&l)).then_some("untranslated")] {
                                                (l.endonym())
                                            }
                                        }
                                    }
                                }
                            }
                            button.switch.sound type="button" hidden aria-pressed="false"
                                aria-label=(t.get("nav.sound")) title=(t.get("nav.sound")) { (icons::sound()) }
                            form.light method="post" action="/light" {
                                input type="hidden" name="back" value=(path);
                                button.switch aria-label=(t.get("nav.light")) title=(t.get("nav.light")) {
                                    (icons::light())
                                }
                            }
                        }
                        @if self.place != "admin" {
                            a.wall.map href=(format!("/{lang}/plan")) title=(t.get("nav.plan_hint"))
                                aria-current=[(self.place == "plan").then_some("page")] {
                                (icons::plan(self.place))
                                span { (t.get("nav.plan")) }
                            }
                        }
                    }
                    (content)
                    @if self.place != "admin" && self.place != "plan" {
                        div #plan.unfolded popover role="dialog" aria-labelledby="plan-title" tabindex="-1"
                            data-rooms=(format!("/{lang}/plan/rooms")) {
                            header {
                                h2 #plan-title { (t.get("nav.plan_title")) }
                                button type="button" popovertarget="plan" popovertargetaction="hide" {
                                    (t.get("nav.plan_close"))
                                }
                            }
                            div.chambers aria-live="polite" {}
                        }
                    }
                }
            }
        }
    }
}

fn short(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "En",
        Lang::Fr => "Fr",
        Lang::Es => "Es",
        Lang::Ar => "ع",
        Lang::Aeb => "Tn",
    }
}
