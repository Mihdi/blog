use maud::{Html as Markup, html};

/// The plan of the house, with the visitor in it.
pub fn plan(place: &str) -> Markup {
    let on = |p: &str| if p == place { "here" } else { "" };
    html! {
        svg.plan viewBox="0 0 34 34" width="34" height="34" aria-hidden="true" {
            path.walls d="M1 1h20v7M21 13v8h-6M10 21H1V1M21 5h12v12H21M5 21v12h15V21" {}
            circle.resident r="1.6" {}
            rect class=(on("home")) x="4" y="4" width="14" height="14" {}
            rect class=(on("article")) x="8" y="8" width="6" height="6" {}
            rect class=(on("about")) x="24" y="8" width="6" height="6" {}
            rect class=(on("contact")) x="9" y="24" width="7" height="6" {}
        }
    }
}

pub fn lamp() -> Markup {
    html! {
        svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" {
            path d="M12 2v5" {}
            path.shade d="M5 15a7 8 0 0 1 14 0z" {}
            path.rays d="M12 18v3M7 17.500l-2 3M17 17.500l2 3" {}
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

/// Lives in the walls and comes out when it is quiet. The client moves it.
pub fn lizard() -> Markup {
    html! {
        div.lizard aria-hidden="true" { svg viewBox="-46 -20 80 40" width="72" height="36" {
            path.tail d="M-10-3.500C-20-4-30-9-45-2C-31-4-21 3-10 3.500z" {}
            g.feet { path d="M8-3L14-13L20-14M-8 3L-13 13L-19 13" {} }
            g.feet { path d="M8 3L14 13L20 14M-8-3L-13-13L-19-13" {} }
            path d="M-13 0C-10-6 6-6 13-3.500C18-7 27-5 31 0C27 5 18 7 13 3.500C6 6-10 6-13 0z" {}
            path.eyes d="M23-3.500h.01M23 3.500h.01" {}
        } }
    }
}

/// Hangs from the ceiling of rooms with a photograph, and of the ringed one.
pub fn spider() -> Markup {
    html! {
        svg.spider viewBox="-24 -400 48 430" width="48" height="430" aria-hidden="true" {
            path.thread d="M0-400V0" {}
            g.feet { path d="M-4 4L-14-4L-18 6M-4 7L-16 4L-20 15M4 9L14 10L15 22" {} }
            g.feet { path d="M4 4L14-4L18 6M4 7L16 4L20 15M-4 9L-14 10L-15 22" {} }
            path d="M0-1a4 4 0 1 1-.1 0M0 6a8 9 0 1 1-.1 0" {}
        }
    }
}
