use crate::render::raw;
use maud::{Html as Markup, html};

/// The plan of the house, with the visitor in it.
pub fn plan(place: &str) -> Markup {
    let on = |p: &str| if p == place { "here" } else { "" };
    html! {
        svg.plan viewBox="0 0 34 34" width="34" height="34" aria-hidden="true" {
            path.walls d="M1 1h20v7M21 13v8h-6M10 21H1V1M21 5h12v12H21M5 21v12h15V21" {}
            rect.resident x="-1.5" y="-1.5" width="3" height="3" {}
            rect class=(on("home")) x="4" y="4" width="14" height="14" {}
            rect class=(on("article")) x="8" y="8" width="6" height="6" {}
            rect class=(on("about")) x="24" y="8" width="6" height="6" {}
            rect class=(on("contact")) x="9" y="24" width="7" height="6" {}
        }
    }
}

/// The sun and the moon, of which the style sheet shows one.
pub fn light() -> Markup {
    html! {
        svg viewBox="0 0 24 24" width="24" height="24" aria-hidden="true" {
            g.sun {
                circle cx="12" cy="12" r="4.500" {}
                circle.shade cx="12" cy="12" r="1.200" {}
                path d="M12 1.500v3.500M12 19v3.500M1.500 12h3.500M19 12h3.500M4.600 4.600l2.200 2.200M17.200 17.200l2.200 2.200M4.600 19.400l2.200-2.200M17.200 6.800l2.200-2.200" {}
            }
            path.moon.shade d="M14.500 3a9 9 0 1 0 6.500 12.500a7.500 7.500 0 0 1-6.500-12.500z" {}
        }
    }
}

pub fn sound() -> Markup {
    html! {
        svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" {
            path d="M3 12c1.500-7 3-7 4.500 0s3 7 4.500 0 3-7 4.500 0 3 5 4.500 0" {}
        }
    }
}

/// Two that live in the walls and come out when it is quiet, and the marks that
/// their steps leave. The client moves them.
pub fn stray() -> Markup {
    html! {
        div.stray aria-hidden="true" { (raw(art::portrait(art::LARGE))) }
        div.stray.shy aria-hidden="true" { (raw(art::portrait(art::SMALL))) }
        div.echoes aria-hidden="true" { @for _ in 0..10 { i {} } }
    }
}

/// Floats in rooms with a photograph.
pub fn floater() -> Markup {
    html! { span.floater aria-hidden="true" { (raw(art::portrait(art::CRYSTAL))) } }
}

/// Hang and stand in rooms with a photograph. Drawn walls have their own.
pub fn keepsakes() -> Markup {
    use art::keepsakes::{alone, cage, metro};
    html! { (raw(alone("hangs", &cage()))) (raw(alone("stands", &metro()))) }
}

/// What it costs to send a letter over the Mediterranean, in both directions.
pub fn postage() -> Markup {
    use art::keepsakes::{khomsa, postage, tower};
    html! { div.postages aria-hidden="true" { (raw(postage(&khomsa()))) (raw(postage(&tower()))) } }
}

/// They walk on top of the door that leads to their room.
pub fn sitters() -> Markup {
    html! {
        div.sitters aria-hidden="true" {
            span { (raw(art::portrait(art::LARGE))) }
            span { (raw(art::portrait(art::SMALL))) }
        }
    }
}

/// Walks along the upper edge of the letter on the contact page.
pub fn reader() -> Markup {
    html! { span.reader aria-hidden="true" { (raw(art::portrait(art::SMALL))) } }
}
