//! What somebody brought along from two countries and pinned to the walls:
//! half of it is French and half of it Tunisian. Nothing here moves, and
//! nothing happens when it is touched.
//!
//! Every drawing lies around the origin and fits into 200 by 200. Lines take
//! the ink of the room. The class `blank` has the colour of the wall and keeps
//! the pattern out, and the class `paint` has the colour of its links.

use super::{line, polar, ring};
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

/// Puts a drawing on a wall.
pub fn at(x: f64, y: f64, size: f64, drawing: &str) -> String {
    format!(
        "<g class=\"keepsake\" stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\" \
         transform=\"translate({x:.0} {y:.0}) scale({size})\">{drawing}</g>"
    )
}

/// The same in a round frame, for walls that are full already.
pub fn framed(x: f64, y: f64, size: f64, drawing: &str) -> String {
    let frame = format!(
        "<circle class=\"blank\" r=\"132\" stroke-width=\"5\"/>{}",
        ring(122.0)
    );
    at(x, y, size, &(frame + drawing))
}

/// One half of something that has two equal ones, and the other half.
fn both(half: &str, how: &str) -> String {
    format!("<path {how} d=\"{half}\"/><path {how} transform=\"scale(-1 1)\" d=\"{half}\"/>")
}

fn dots(places: impl IntoIterator<Item = (f64, f64)>, r: f64) -> String {
    let mut path = String::new();
    for (x, y) in places {
        let _ = write!(
            path,
            "M{:.1} {y:.1}a{r} {r} 0 1 0 {1} 0a{r} {r} 0 1 0 -{1} 0z",
            x - r,
            2.0 * r
        );
    }
    format!("<path stroke=\"none\" fill=\"currentColor\" d=\"{path}\"/>")
}

fn look(size: f64) -> String {
    format!(
        "<g transform=\"scale({size})\"><path class=\"blank\" d=\"M-60 0Q0 -58 60 0Q0 58 -60 0Z\"/>\
         <circle class=\"paint\" r=\"25\"/><circle class=\"blank\" r=\"15\"/>\
         <circle fill=\"currentColor\" stroke=\"none\" r=\"8\"/></g>"
    )
}

/// The eye that looks back, with rays instead of lashes.
pub fn eye() -> String {
    let mut rays = String::new();
    for i in 0..9 {
        let a = PI + (f64::from(i) + 1.0) / 10.0 * PI;
        let long = if i % 2 == 0 { 92.0 } else { 80.0 };
        line(&mut rays, polar(62.0, a), polar(long, a));
    }
    // A tear for each fish that got away.
    let drops = dots([(-28.0, 44.0), (0.0, 56.0), (28.0, 44.0)], 5.0);
    format!("<path d=\"{rays}\"/>{}{drops}", look(1.35))
}

/// A khomsa, the way silversmiths cut it: two thumbs, fingers down.
pub fn khomsa() -> String {
    let hand = "M0 -92C34 -92 52 -72 52 -44L53 -6C54 8 63 10 67 0C71 -10 86 -9 88 4C91 24 74 40 57 37\
                C50 36 46 33 43 29V64A14 14 0 0 1 15 64V82A15 15 0 0 1 0 97";
    let lines = "M15 30V64M43 29V4M0 -80C24 -80 40 -66 41 -44M22 44L29 52L36 44M22 58L29 66L36 58M0 58L7 66M0 72L7 80";
    let rim = (0..7).map(|i| polar(31.0, PI + (f64::from(i) + 0.5) / 7.0 * PI));
    let rim: Vec<_> = rim.map(|(x, y)| (x, y - 34.0)).collect();
    format!(
        "{}{}<circle class=\"blank\" cy=\"-98\" r=\"7\"/>{}<g transform=\"translate(0 -20)\">{}</g>",
        both(hand, "class=\"blank\""),
        both(lines, "stroke-width=\"2\""),
        dots(rim, 2.6),
        look(0.55)
    )
}

/// The sign of Tanit on a stone, as they stood in Carthage.
pub fn tanit() -> String {
    "<path class=\"blank\" d=\"M-58 100V-62L0 -104L58 -62V100Z\"/>\
         <path stroke-width=\"2\" d=\"M-48 90V-56L0 -91L48 -56V90Z\"/>\
         <path class=\"paint\" d=\"M0 -6L34 66H-34Z\"/>\
         <path stroke-width=\"6\" d=\"M-36 -22V-8H36V-22\"/>\
         <circle fill=\"currentColor\" cy=\"-30\" r=\"14\"/>\
         <path d=\"M-17 -58A18 18 0 0 0 17 -58A22 22 0 0 1 -17 -58Z\" fill=\"currentColor\"/>\
         <path stroke-width=\"2\" d=\"M-48 78H48\"/>"
        .to_string()
}

/// The fish that hangs over doors and brings luck.
pub fn fish() -> String {
    let mut scales = String::new();
    for col in 0..5 {
        for row in 0..4 - col / 2 {
            let x = -18.0 + f64::from(col) * 16.0;
            let y = (f64::from(row) - f64::from(3 - col / 2) / 2.0) * 17.0;
            let _ = write!(scales, "M{x:.0} {:.1}a8.5 8.5 0 0 1 0 17", y - 8.5);
        }
    }
    format!(
        "<path class=\"blank\" d=\"M-92 4C-66 -44 -4 -50 52 -8L92 -38C84 -12 84 12 92 38L52 8C-4 50 -66 48 -92 4Z\"/>\
         <path d=\"M-44 -34C-30 -12 -30 14 -44 36M-24 -40L-2 -58L16 -30M-14 38L2 52L14 28M62 -4L82 -18M62 4L82 18M64 0H80\"/>\
         <path stroke-width=\"2\" d=\"{scales}\"/>\
         <circle class=\"paint\" cx=\"-62\" cy=\"-6\" r=\"9\"/><circle fill=\"currentColor\" stroke=\"none\" cx=\"-62\" cy=\"-6\" r=\"4\"/>"
    )
}

/// A cage from Sidi Bou Said. Nobody is in it, and its door is open.
pub fn cage() -> String {
    let mut wires = String::new();
    for i in 0..6 {
        let x = f64::from(i) * 11.0;
        let _ = write!(wires, "M{x} 70V-18Q{x} {:.0} 0 -74", -52.0 - x * 0.1);
    }
    let curl = "M0 24C10 8 30 10 30 22C30 32 18 32 18 24M0 24C10 40 30 38 30 26";
    format!(
        "{}{}{}<path stroke-width=\"4\" d=\"M-62 70H62M-55 -18H55M-55 46H55M-48 82H48M-62 70L-48 82M62 70L48 82\"/>\
         <path class=\"blank\" d=\"M-17 70V46H17V70Z\"/><path d=\"M17 70L36 78V52L17 46\"/>\
         <circle cy=\"-82\" r=\"8\"/><path d=\"M0 -90V-110\"/>{}",
        both(
            "M0 -74Q60 -58 58 -18V70H0Z",
            "stroke=\"none\" class=\"blank\""
        ),
        both(&wires, "stroke-width=\"2\""),
        both(curl, ""),
        dots([(-55.0, -18.0), (55.0, -18.0), (0.0, -74.0)], 5.0)
    )
}

/// The round harbour of Carthage from above: sheds for ships all around, an
/// island with more of them, and the way out to the merchants and the sea.
pub fn harbour() -> String {
    let mut sheds = String::new();
    for i in 0..60 {
        let a = (f64::from(i) + 0.5) / 60.0 * TAU;
        if (a - PI / 2.0).abs() > 0.2 {
            line(&mut sheds, polar(62.0, a), polar(76.0, a));
        }
        if i % 2 == 0 && (a + PI / 2.0).rem_euclid(TAU) > 0.2 {
            line(&mut sheds, polar(18.0, a), polar(32.0, a));
        }
    }
    format!(
        "<g transform=\"translate(0 -22)\"><path class=\"blank\" d=\"M-12 75A76 76 0 1 1 12 75V88H34V124H-34V88H-12Z\"/>\
         <path d=\"M-12 61A62 62 0 1 1 12 61\"/><path stroke-width=\"2\" d=\"{sheds}M-34 106H-46M34 106H46M0 32V61\"/>\
         {}<circle class=\"paint\" r=\"9\"/></g>",
        ring(32.0) + &ring(18.0)
    )
}

/// Oil or wine went over the sea in these. This one never arrived.
pub fn amphora() -> String {
    both(
        "M0 -92H15V-80H11V-56C38 -46 42 -22 38 6C34 44 14 66 8 96H0",
        "class=\"blank\"",
    ) + &both(
        "M11 -74C34 -80 44 -58 33 -38M0 -80H11M0 -56H11",
        "stroke-width=\"4\"",
    ) + "<path stroke-width=\"2\" d=\"M-37 -26H37M-39 -14H39M-36 20H36M-39 -14L-28 20L-16 -14L-4 20L8 -14L20 20L32 -14\"/>"
}

/// The tower in Paris, as its engineers saw it: mostly holes.
pub fn tower() -> String {
    // How far the outside is from the middle at every height.
    let wide = |y: f64| 3.0 + 57.0 * (-(98.0 - y) / 52.0).exp();
    let mut side = String::new();
    let mut lattice = String::new();
    let mut last = (wide(98.0), 98.0);
    let _ = write!(side, "M{:.1} {:.1}", last.0, last.1);
    let mut y = 98.0;
    while y > -76.0 {
        let step = (wide(y) * 0.42).clamp(9.0, 16.0);
        y -= step;
        let next = (wide(y), y);
        let _ = write!(side, "L{:.1} {:.1}", next.0, next.1);
        // Legs are open between them up to the second floor.
        let inner = |p: (f64, f64)| if p.1 > 8.0 { p.0 * 0.56 } else { 0.0 };
        let _ = write!(
            lattice,
            "M{:.1} {:.1}L{:.1} {:.1}M{:.1} {:.1}L{:.1} {:.1}",
            inner(last),
            last.1,
            next.0,
            next.1,
            last.0,
            last.1,
            inner(next),
            next.1
        );
        last = next;
    }
    let legs = both(
        &format!("{side}H0V8H{:.1}L{:.1} 98Z", wide(8.0) * 0.56, 60.0 * 0.56),
        "class=\"blank\"",
    );
    format!(
        "{legs}{}{}<path class=\"paint\" d=\"M-33 46H33V54H-33ZM-17 4H17V11H-17ZM-6 -72H6V-66H-6Z\"/>\
         <path d=\"M0 -76V-104M-31 98A31 40 0 0 1 31 98M-66 98H-28M28 98H66\"/>",
        both(&lattice, "stroke-width=\"1.6\""),
        both("M0 60A32 36 0 0 1 30 84", "stroke-width=\"2\"")
    )
}

/// A window of a cathedral. Twelve of everything.
pub fn rose() -> String {
    let mut petals = String::new();
    let mut panes = String::new();
    for i in 0..12 {
        let a = f64::from(i) * 30.0;
        let _ = write!(
            petals,
            "<g transform=\"rotate({a})\"><path d=\"M0 -26L9 -58A9.500 9.500 0 0 1 -9 -58Z\"/>\
             <circle cy=\"-83\" r=\"11\" transform=\"rotate(15)\"/></g>"
        );
        let _ = write!(
            panes,
            "<circle cy=\"-83\" r=\"4\" transform=\"rotate({})\"/>",
            a + 15.0
        );
    }
    format!(
        "<circle class=\"blank\" r=\"100\"/>{}{petals}<g class=\"paint\">{panes}<circle r=\"9\"/></g>{}",
        ring(71.0),
        ring(20.0)
    )
}

/// The way down to the metro, as Hector Guimard bent it.
pub fn metro() -> String {
    let stalk = "M74 98C70 50 82 10 72 -34C66 -62 46 -76 30 -70M72 -34C76 -58 88 -66 84 -82M72 40C60 30 58 14 73 4";
    let lamp = "M20 -74C24 -92 46 -88 46 -72C44 -60 24 -58 20 -74Z";
    format!(
        "{}{}<path class=\"blank\" d=\"M-58 -46Q0 -62 58 -46L54 -14Q0 -28 -54 -14Z\"/>\
         <path stroke-width=\"5\" d=\"M-42 -24V-40L-35 -30L-28 -41V-26M-9 -43H-19V-27H-9M-19 -35H-11M-4 -44H10M3 -44V-28M16 -27V-43H22A5 5 0 0 1 22 -33H16M21 -33L27 -26M38 -34m-6 0a6 7 0 1 0 12 0a6 7 0 1 0 -12 0\"/>\
         <path stroke-width=\"2\" d=\"M-73 58H73M-74 98H74M-60 98V58M-44 98V58M-28 98V58M28 98V58M44 98V58M60 98V58M-28 98L-20 90H20L28 98M-20 90V82H20V90M-20 82L-14 74H14L20 82\"/>",
        both(stalk, "stroke-width=\"5\""),
        both(lamp, "class=\"paint\"")
    )
}

/// Four wheels under an umbrella. It stands on y = 50.
pub fn deux_chevaux() -> String {
    let mut roof = String::new();
    for i in 0..7 {
        let x = -44.0 + f64::from(i) * 9.0;
        let _ = write!(roof, "M{x} -55v5");
    }
    let wheel = |x: f64| {
        format!(
            "<g transform=\"translate({x} 31)\"><circle class=\"blank\" r=\"19\" stroke-width=\"5\"/>{}{}</g>",
            ring(9.0),
            dots([(0.0, 0.0)], 3.0)
        )
    };
    format!(
        "{}{}<path class=\"blank\" d=\"M-92 32C-96 6 -92 -10 -82 -24C-68 -50 -50 -58 -22 -58C0 -58 16 -56 22 -50L34 -20\
         L70 -14C78 -12 80 -4 82 32H42L38 38H-36L-40 32Z\"/>\
         <path class=\"blank\" d=\"M36 34C36 0 78 -4 98 24L94 32C80 8 54 10 50 34Z\"/>\
         <path d=\"M-92 32C-90 4 -48 4 -44 34M-38 36V-46M2 38V-46M-76 -18C-68 -36 -58 -46 -44 -46H16L26 -18ZM32 -20V34M34 -20L22 -50\"/>\
         <path stroke-width=\"2\" d=\"{roof}M-32 -10H-22M8 -10H18M-92 34H-102V22M94 32H104V20M40 -14L72 -8M40 -8L66 -4M40 -2L52 0M-34 26H30M66 -14V-24\"/>\
         <circle class=\"paint\" cx=\"68\" cy=\"-28\" r=\"9\"/>",
        wheel(-66.0),
        wheel(68.0)
    )
}

/// Water walked on arches in both countries, and the same people built them.
/// On the left it crosses the Gard, on the right it is on its way from
/// Zaghouan to Carthage, and has lost a few stones.
pub fn aqueduct() -> String {
    let mut out = String::new();
    let mut arches = String::new();
    let mut arch = |x: f64, foot: f64, wide: f64, high: f64| {
        let r = wide / 2.0;
        let _ = write!(
            arches,
            "M{x:.0} {foot:.0}v-{:.0}a{r:.0} {r:.0} 0 0 1 {wide:.0} 0v{:.0}",
            high - r,
            high - r
        );
        let _ = write!(
            arches,
            "m7 -{:.0}a{:.0} {:.0} 0 0 0 -{:.0} 0",
            high - r,
            r + 7.0,
            r + 7.0,
            wide + 14.0
        );
    };
    for i in 0..6 {
        arch(20.0 + f64::from(i) * 100.0, 300.0, 76.0, 104.0);
        arch(20.0 + f64::from(i) * 100.0, 180.0, 76.0, 100.0);
    }
    for i in 0..21 {
        arch(12.0 + f64::from(i) * 28.0, 64.0, 18.0, 30.0);
    }
    // Two are missing on the other side, and one has only half of itself.
    for i in [0, 1, 2, 4, 5, 7] {
        arch(716.0 + f64::from(i) * 84.0, 300.0, 52.0, 150.0);
    }
    let _ = write!(
        out,
        "<path d=\"M0 300V68H612V300M0 60H606V22H0M0 188H612M0 180H612M0 68H612\
         M700 300V122L712 116V108H952L958 120L950 134L958 150L952 166V300\
         M1032 300V160L1040 150L1036 132L1046 120V108H1190L1202 118L1196 140L1208 156L1204 180V300\
         M1288 300V170L1294 150L1290 128L1300 112H1360L1372 126L1364 146L1374 170V300M700 122H954M1046 122H1200M-100 300H1500\"/>\
         <path d=\"{arches}\"/>\
         <path stroke-width=\"2\" d=\"M972 300l8 -14h20l6 14M1010 300l6 -9h10l4 9M1226 300l10 -18h16l12 18M626 300l5 -9h12l6 9\"/>"
    );
    format!(
        "<svg class=\"aqueduct\" viewBox=\"0 0 1400 310\" preserveAspectRatio=\"xMidYMax slice\" aria-hidden=\"true\" \
         focusable=\"false\" stroke-width=\"3\">{out}</svg>"
    )
}

/// Squares, as weavers count them: a lozenge from a margoum.
const MARGOUM: [&str; 7] = [
    "...#...", "..#.#..", ".#.#.#.", "#.#o#.#", ".#.#.#.", "..#.#..", "...#...",
];

/// And the tower, if a weaver had to do it.
const TOWER: [&str; 11] = [
    "....#....",
    "....#....",
    "....#....",
    "...###...",
    "...#.#...",
    "...ooo...",
    "...#.#...",
    "..##.##..",
    "..ooooo..",
    ".##...##.",
    "##.....##",
];

fn woven(rows: &[&str], left: f64, top: f64, cell: f64) -> String {
    let (mut ink, mut paint) = (String::new(), String::new());
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.bytes().enumerate().filter(|(_, c)| *c != b'.') {
            let path = if c == b'o' { &mut paint } else { &mut ink };
            let _ = write!(
                path,
                "M{:.1} {:.1}h21v21h-21z",
                left + x as f64 * cell + 1.5,
                top + y as f64 * cell + 1.5
            );
        }
    }
    format!(
        "<g class=\"keepsake\" stroke=\"none\"><path fill=\"currentColor\" d=\"{ink}\"/><path class=\"paint\" d=\"{paint}\"/></g>"
    )
}

/// Both of them, on the squares of a wall that is made of squares. Its pattern
/// starts at `peak` and grows by one square to both sides in every row.
pub fn weaving(cell: f64, peak: i32) -> String {
    let right = f64::from((peak + 12).min(41));
    woven(&MARGOUM, 3.0 * cell, 5.0 * cell, cell) + &woven(&TOWER, right * cell, 0.0, cell)
}

/// Two leaves with nails in them, for an arch around `x` with this radius. The
/// nails are the pattern, and the small door in the large one is for people.
pub fn studded(x: f64, foot: f64, spring: f64, r: f64) -> String {
    let mut nails = Vec::new();
    let high = foot - spring;
    // Along the edge, once around.
    for i in 0..=22 {
        let (dx, dy) = polar(r * 0.9, PI + f64::from(i) / 22.0 * PI);
        nails.push((dx, spring + dy));
    }
    for i in 1..13 {
        let y = spring + f64::from(i) * (high - 10.0) / 12.0;
        nails.extend([(-r * 0.9, y), (r * 0.9, y)]);
    }
    for side in [-1.0, 1.0] {
        // The leaves meet in a half of a flower each, over a net of lozenges.
        for (share, count) in [(0.62, 13), (0.46, 11), (0.16, 5)] {
            for i in 0..count {
                let a = PI + (f64::from(i) + 0.5) / f64::from(count) * PI / 2.0;
                let (dx, dy) = polar(r * share, a);
                nails.push((side * dx, spring + dy));
            }
        }
        for band in [0.06, 0.94] {
            for i in 0..8 {
                nails.push((side * r * (0.09 + f64::from(i) * 0.1), spring + high * band));
            }
        }
        for i in 0..=16 {
            let t = f64::from(i) / 16.0;
            let wave = (t * 2.0).fract();
            let x = 0.5 + 0.24 * (1.0 - (wave * 4.0 - 2.0).abs());
            nails.push((side * r * (x + 0.08), spring + high * (0.14 + 0.72 * t)));
            nails.push((side * r * (1.08 - x), spring + high * (0.14 + 0.72 * t)));
        }
    }
    format!(
        "<g class=\"keepsake\" stroke-width=\"3\" transform=\"translate({x:.1} 0)\">\
         <path class=\"blank\" d=\"M-{r:.1} {foot:.1}V{spring:.1}A{r:.1} {r:.1} 0 0 1 {r:.1} {spring:.1}V{foot:.1}Z\"/>\
         <path d=\"M0 {:.1}V{foot:.1}\"/>{}</g>",
        spring - r,
        dots(nails, 3.4)
    )
}

/// The window over a portal, for an arch like the one above.
pub fn tympanum(x: f64, foot: f64, spring: f64, r: f64) -> String {
    let mut lines = String::new();
    // Thin columns to both sides of the way in, each with its own head.
    for k in 0..4 {
        let c = r * (0.94 - f64::from(k) * 0.13);
        let _ = write!(
            lines,
            "M{c:.1} {foot:.1}V{:.1}h-9v-9h18v9h-9",
            spring + 26.0
        );
    }
    format!(
        "<g class=\"keepsake\" stroke-width=\"3\" transform=\"translate({x:.1} 0)\">\
         <path class=\"blank\" d=\"M-{r:.1} {foot:.1}V{spring:.1}A{r:.1} {r:.1} 0 0 1 {r:.1} {spring:.1}V{foot:.1}Z\"/>\
         {}<path d=\"M-{r:.1} {1:.1}H{r:.1}\"/><g transform=\"translate(0 {2:.1}) scale({3:.2})\">{4}</g></g>",
        both(&lines, "stroke-width=\"2.5\""),
        spring + 8.0,
        spring - r * 0.42,
        r * 0.0052,
        rose()
    )
}

/// A postage stamp for a letter: a drawing with teeth around it.
pub fn postage(drawing: &str) -> String {
    // Paper that went through the machine that makes the holes.
    let mut edge = String::from("M-90 -110");
    for (n, step) in [(9, "a5 5 0 0 0 10 0h10"), (11, "a5 5 0 0 0 0 10v10")] {
        for _ in 0..n {
            edge.push_str(step);
        }
    }
    for (n, step) in [(9, "a5 5 0 0 0 -10 0h-10"), (11, "a5 5 0 0 0 0 -10v-10")] {
        for _ in 0..n {
            edge.push_str(step);
        }
    }
    format!(
        "<svg class=\"postage\" viewBox=\"-96 -116 192 232\" aria-hidden=\"true\" focusable=\"false\" \
         stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\">\
         <path class=\"blank\" stroke-width=\"1.5\" d=\"{edge}z\"/><path stroke-width=\"2\" d=\"M-74 -94H74V94H-74Z\"/>\
         <g transform=\"scale(.74)\">{drawing}</g></svg>"
    )
}

/// For walls that are a photograph.
pub fn alone(class: &str, drawing: &str) -> String {
    format!(
        "<svg class=\"keepsake {class}\" viewBox=\"-105 -105 210 210\" aria-hidden=\"true\" focusable=\"false\" \
         stroke-width=\"3\" stroke-linejoin=\"round\" stroke-linecap=\"round\">{drawing}</svg>"
    )
}
