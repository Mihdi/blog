//! Everything in `keepsakes.rs`, large, to look at while drawing it.
use art::keepsakes::*;

fn main() {
    println!(
        "<style>body{{margin:0;display:grid;grid-template-columns:repeat(6,1fr);background:#1554b5;color:#eef6ff}}\
         svg{{width:100%;fill:none;stroke:currentColor}}.blank{{fill:#1554b5}}.paint{{fill:#a5f3ff}}.aqueduct{{grid-column:1/-1}}</style>"
    );
    for one in [
        khomsa(),
        eye(),
        tanit(),
        fish(),
        cage(),
        harbour(),
        amphora(),
        tower(),
        rose(),
        metro(),
        deux_chevaux(),
    ] {
        println!("{}", alone("", &one));
    }
    println!("{}{}{}", postage(&khomsa()), postage(&tower()), aqueduct());
    println!(
        "<svg viewBox='0 0 400 600'>{}</svg>",
        studded(200.0, 560.0, 220.0, 150.0)
    );
}
