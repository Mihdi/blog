//! All murals on one page, to look at while drawing them.
fn main() {
    let mut s = String::from(
        "<style>.pose.two,.glow,.flip,.hit{visibility:hidden}</style><body style='margin:0;display:grid;grid-template-columns:repeat(4,1fr);gap:8px'>",
    );
    s += &tile(&art::threshold());
    for i in 1..12 {
        s += &tile(&art::mural(i));
    }
    println!("{s}");
}

fn tile(mural: &str) -> String {
    format!(
        "<div style='--accent:#ff4fb4;--spark:#27dfff;background:#13072b;aspect-ratio:1;overflow:hidden'>{mural}</div>"
    )
}
