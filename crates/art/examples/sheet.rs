fn main() {
    let mut s = String::from(
        "<body style='margin:0;display:grid;grid-template-columns:repeat(6,1fr);gap:8px'>",
    );
    for i in 0..12 {
        s += &format!(
            "<div style='color:#eef;background:#2347d4;aspect-ratio:1;overflow:hidden'>{}</div>",
            art::mural(i)
        );
    }
    println!("{s}");
}
