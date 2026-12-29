//! Whoever lives in the walls: a few loose squares, in two poses.
//!
//! None of them is a picture of anything. There are no faces, no legs and no
//! animals here on purpose. Two squares that close at the same time are enough
//! for a reader to see somebody, and a small square that waits for a large one
//! is enough for a story. To add one, draw it here and give it a habit in
//! `80-life.css`, but leave the seeing to the reader.

use std::fmt::Write;

type Pose = [&'static str; 7];

pub const TWO: usize = 0;
pub const LARGE: usize = 1;
pub const SMALL: usize = 2;
pub const CORNER: usize = 3;
pub const GAP: usize = 4;
pub const CRYSTAL: usize = 5;
pub const SPARK: usize = 6;

const BEINGS: [[Pose; 2]; 7] = [
    // Two. Now and then they are thinner.
    [
        [
            ".......", ".......", ".#...#.", ".#...#.", ".#...#.", ".......", ".......",
        ],
        [
            ".......", ".......", ".......", ".......", ".#...#.", ".......", ".......",
        ],
    ],
    // A large one, with something loose above it
    [
        [
            "....#..", ".......", ".#####.", ".#####.", ".#####.", ".#####.", ".#####.",
        ],
        [
            ".......", "....#..", ".......", "#######", "#######", "#######", "#######",
        ],
    ],
    // A small one
    [
        [
            ".......", ".......", ".......", ".......", "..##...", "..##...", "..##...",
        ],
        [
            ".......", ".......", ".......", ".......", ".......", ".###...", ".###...",
        ],
    ],
    // A corner that cannot hold on to its last square
    [
        [
            ".......", ".##....", ".##....", ".##....", ".####..", ".####.#", ".......",
        ],
        [
            ".......", ".......", ".##....", ".##...#", ".####..", ".####..", ".......",
        ],
    ],
    // A block with a gap that wanders through it
    [
        [
            ".......", "#####..", "#.###..", "#####..", ".......", "#####..", ".......",
        ],
        [
            ".......", "..#####", "..###.#", "..#####", ".......", "..#####", ".......",
        ],
    ],
    // One that turns, although it is flat
    [
        [
            "...#...", "..###..", ".##.##.", "##...##", ".##.##.", "..###..", "...#...",
        ],
        [
            "...#...", "...#...", "..###..", "..#.#..", "..###..", "...#...", "...#...",
        ],
    ],
    // A spark
    [
        [
            ".......", "...#...", "...#...", ".##.##.", "...#...", "...#...", ".......",
        ],
        [
            ".......", ".......", ".......", "...#...", ".......", ".......", ".......",
        ],
    ],
];

/// One path for each pose, around the origin, and a larger empty one that is
/// easier to hit. One square is `size` wide.
pub fn being(kind: usize, size: i32) -> String {
    let mut out = String::new();
    for (pose, class) in BEINGS[kind % BEINGS.len()].iter().zip(["pose", "pose two"]) {
        let _ = write!(out, "<path class=\"{class}\" d=\"");
        for (y, row) in pose.iter().enumerate() {
            let row = row.as_bytes();
            let mut x = 0;
            while x < row.len() {
                let run = row[x..].iter().take_while(|c| **c == b'#').count();
                if run > 0 {
                    // Half a square to the left, so that the middle is at zero.
                    let left = (2 * x as i32 - 7) * size / 2;
                    let top = (y as i32 - 3) * size;
                    let wide = run as i32 * size;
                    let _ = write!(out, "M{left} {top}h{wide}v{size}h-{wide}z");
                }
                x += run.max(1);
            }
        }
        out.push_str("\"/>");
    }
    let (far, wide) = (5 * size, 10 * size);
    let _ = write!(
        out,
        "<path class=\"hit\" fill=\"none\" stroke=\"none\" d=\"M-{far} -{far}h{wide}v{wide}h-{wide}z\"/>"
    );
    out
}

/// A being on its own.
pub fn portrait(kind: usize) -> String {
    format!(
        "<svg class=\"being k{kind}\" viewBox=\"-8 -8 16 16\" width=\"32\" height=\"32\" \
         aria-hidden=\"true\" focusable=\"false\">{}</svg>",
        being(kind, 2)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_being_is_little_and_moves() {
        for (kind, poses) in BEINGS.iter().enumerate() {
            assert_ne!(poses[0], poses[1], "being {kind} never moves");
            for row in poses.iter().flatten() {
                assert_eq!(row.len(), 7, "being {kind}: {row}");
            }
        }
    }
}
