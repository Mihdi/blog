//! How blood is scrawled, how it finds its place in letters, and how it runs out of them.

/// How far every pixel is from the edge of the letters, in pixels: more than
/// zero inside them, less outside. `cover` says how much of each pixel the
/// letters cover, from 0 to 255.
pub fn distance(cover: &[u8], wide: usize) -> Vec<f32> {
    let high = cover.len() / wide.max(1);
    // The edge runs through the pixels that are half covered.
    let (mut outside, mut inside): (Vec<f32>, Vec<f32>) = cover
        .iter()
        .map(|&a| match a {
            0 => (FAR, 0.0),
            255 => (0.0, FAR),
            a => {
                let a = f32::from(a) / 255.0;
                ((0.5 - a).max(0.0).powi(2), (a - 0.5).max(0.0).powi(2))
            }
        })
        .unzip();
    squares(&mut outside, wide, high);
    squares(&mut inside, wide, high);
    inside
        .iter()
        .zip(&outside)
        .map(|(i, o)| i.sqrt() - o.sqrt())
        .collect()
}

const FAR: f32 = 1e10;

/// Felzenszwalb and Huttenlocher: the squared distance to the nearest zero,
/// first along the columns and then along the rows.
fn squares(grid: &mut [f32], wide: usize, high: usize) {
    let long = wide.max(high);
    let mut line = vec![0.0; long];
    let (mut at, mut from) = (vec![0_usize; long], vec![0.0_f32; long + 1]);
    for x in 0..wide {
        for y in 0..high {
            line[y] = grid[y * wide + x];
        }
        envelope(&line[..high], &mut at, &mut from, |y, d| {
            grid[y * wide + x] = d;
        });
    }
    for row in grid.chunks_exact_mut(wide) {
        line[..wide].copy_from_slice(row);
        envelope(&line[..wide], &mut at, &mut from, |x, d| row[x] = d);
    }
}

/// The lowest of the parabolas that stand on every point of a line.
fn envelope(line: &[f32], at: &mut [usize], from: &mut [f32], mut put: impl FnMut(usize, f32)) {
    let mut k = 0;
    at[0] = 0;
    from[0] = -FAR;
    from[1] = FAR;
    for q in 1..line.len() {
        loop {
            let r = at[k];
            let (a, b) = (q as f32, r as f32);
            let meet = (line[q] - line[r] + a * a - b * b) / (2.0 * (a - b));
            if meet > from[k] {
                k += 1;
                at[k] = q;
                from[k] = meet;
                from[k + 1] = FAR;
                break;
            }
            if k == 0 {
                at[0] = q;
                break;
            }
            k -= 1;
        }
    }
    let mut k = 0;
    for q in 0..line.len() {
        while from[k + 1] < q as f32 {
            k += 1;
        }
        let far = q as f32 - at[k] as f32;
        put(q, far * far + line[at[k]]);
    }
}

/// The cover of the letters from 0 to 1, without hard edges: three times the
/// mean of `reach` pixels to every side.
pub fn soften(cover: &[u8], wide: usize, reach: usize) -> Vec<f32> {
    let mut grid: Vec<f32> = cover.iter().map(|&a| f32::from(a) / 255.0).collect();
    let high = grid.len() / wide.max(1);
    let mut line = vec![0.0; wide.max(high)];
    for _ in 0..3 {
        for y in 0..high {
            mean(&mut grid, &mut line, y * wide, 1, wide, reach);
        }
        for x in 0..wide {
            mean(&mut grid, &mut line, x, wide, high, reach);
        }
    }
    grid
}

fn mean(grid: &mut [f32], line: &mut [f32], from: usize, step: usize, long: usize, reach: usize) {
    for (i, v) in line[..long].iter_mut().enumerate() {
        *v = grid[from + i * step];
    }
    let share = 1.0 / (2 * reach + 1) as f32;
    let mut sum: f32 = line[..long.min(reach)].iter().sum();
    for i in 0..long {
        if i + reach < long {
            sum += line[i + reach];
        }
        if i > reach {
            sum -= line[i - reach - 1];
        }
        grid[from + i * step] = sum * share;
    }
}

/// Smooth chance on a plane, from -1 to 1.
pub fn cloud(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let soft = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (soft(x - i), soft(y - j));
    let corner = |a: f32, b: f32| {
        let n = ((i + a) as i32)
            .wrapping_mul(374_761_393)
            .wrapping_add(((j + b) as i32).wrapping_mul(668_265_263));
        let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 32767.5 - 1.0
    };
    let top = corner(0.0, 0.0) * (1.0 - u) + corner(1.0, 0.0) * u;
    let bottom = corner(0.0, 1.0) * (1.0 - u) + corner(1.0, 1.0) * u;
    top * (1.0 - v) + bottom * v
}

/// A point on the way of the pen, in sizes of a letter: `y` goes down from the
/// line, and `press` is how hard the pen is held, around 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nib {
    pub x: f32,
    pub y: f32,
    pub press: f32,
}

/// How far apart the points of a scrawl are.
pub const GRAIN: f32 = 0.013;

/// Handwriting that nobody can read. It has the length of the word, and its
/// tall and hanging letters in the right places, so the eye believes that it
/// says something.
pub fn scrawl(word: &str, wide: f32, seed: f32) -> Vec<Nib> {
    // Every letter is one to three turns of the pen: how high it goes, or how
    // low, and how wide the loop is.
    let mut turns: Vec<(f32, f32)> = Vec::new();
    let mut dabs: Vec<(f32, f32)> = Vec::new();
    for (i, c) in word.chars().enumerate() {
        let any = |k: f32| cloud(seed * 37.0 + i as f32 * 1.7, k * 5.3);
        let small = 0.44 + 0.12 * any(1.0);
        let count = match c {
            'm' | 'w' => 2,
            'i' | 'l' | 't' | 'r' | 'j' | '\'' | '’' | ',' | '.' | ':' | 's' | 'c' | 'e' | 'o'
            | 'v' => 1,
            _ => 2,
        };
        for turn in 0..count {
            let high = match c {
                'b' | 'h' | 'k' | 'l' | 'f' | 't' if turn == 0 => 0.86 + 0.12 * any(2.0),
                'd' if turn == 1 => 0.88 + 0.12 * any(2.0),
                'g' | 'j' | 'p' | 'q' | 'y' if turn == count - 1 => -0.46 - 0.1 * any(2.0),
                '.' | ',' | ':' => 0.1,
                c if c.is_uppercase() && turn == 0 => 0.95,
                _ => small + 0.1 * any(3.0 + turn as f32),
            };
            turns.push((high, 0.08 + 0.08 * any(7.0 + turn as f32)));
        }
        if matches!(
            c,
            'i' | 'j' | 'é' | 'è' | 'ê' | 'à' | 'À' | '\'' | '’' | ':'
        ) {
            let high = if c.is_uppercase() { 1.05 } else { 0.72 };
            dabs.push((turns.len() as f32 - 0.5, high));
        }
    }
    let step = wide / turns.len().max(1) as f32;
    let place = |at: f32| {
        let n = (at as usize).min(turns.len() - 1);
        let (high, round) = turns[n];
        let (sin, cos) = ((at - n as f32) * std::f32::consts::TAU).sin_cos();
        let y = -high * (1.0 - cos) / 2.0;
        // It leans to the right, and wanders around its line.
        let wander = 0.05 * cloud(seed * 11.0 + at * 0.4, 3.0);
        ((at * step - round * sin - 0.2 * y), y + wander)
    };
    let mut path = Vec::new();
    if turns.is_empty() {
        return path;
    }
    let fine = turns.len() * 260;
    let mut last = place(0.0);
    let mut way = 0.0;
    for i in 1..=fine {
        let next = place(i as f32 / fine as f32 * turns.len() as f32);
        let (dx, dy) = (next.0 - last.0, next.1 - last.1);
        let long = dx.hypot(dy);
        way += long;
        if way >= GRAIN {
            way -= GRAIN;
            // Down is heavy, up is light.
            let press = 0.95
                + 0.36 * dy / long.max(1e-6)
                + 0.2 * cloud(seed * 23.0 + i as f32 * 0.008, 9.0);
            path.push(Nib {
                x: next.0,
                y: next.1,
                press,
            });
        }
        last = next;
    }
    for (at, high) in dabs {
        for i in 0..12 {
            let t = i as f32 / 11.0;
            path.push(Nib {
                x: at * step + 0.2 * high + 0.1 * t,
                y: -high - 0.06 * t,
                press: 1.3 - 0.6 * t,
            });
        }
    }
    path
}

/// Gives every point of a scrawl a place in the letters that is not far away.
/// Both are cut into narrow columns, and each column is handed out from top to
/// bottom. Returns an index into `to` for every one of `from`.
pub fn pair(from: &[(f32, f32)], to: &[(f32, f32)]) -> Vec<usize> {
    let order = |points: &[(f32, f32)]| {
        let mut order: Vec<usize> = (0..points.len()).collect();
        order.sort_by(|a, b| points[*a].0.total_cmp(&points[*b].0));
        order
    };
    let (mut ours, mut theirs) = (order(from), order(to));
    let mut out = vec![0; from.len()];
    if to.is_empty() {
        return out;
    }
    let columns = (from.len() / 40).max(1);
    let cut = |long: usize, n: usize| long * n / columns;
    for n in 0..columns {
        let a = cut(ours.len(), n)..cut(ours.len(), n + 1);
        let b = cut(theirs.len(), n)..cut(theirs.len(), n + 1);
        let b = if b.is_empty() {
            b.start.min(to.len() - 1)..b.start.min(to.len() - 1) + 1
        } else {
            b
        };
        let (ours, theirs) = (&mut ours[a], &mut theirs[b]);
        ours.sort_by(|a, b| from[*a].1.total_cmp(&from[*b].1));
        theirs.sort_by(|a, b| to[*a].1.total_cmp(&to[*b].1));
        for (i, one) in ours.iter().enumerate() {
            out[*one] = theirs[i * theirs.len() / ours.len()];
        }
    }
    out
}

/// A drop that gathers at the foot of a letter and runs down. Lengths are in
/// the size of the letters, times in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub x: f32,
    /// Where it hangs at first.
    pub foot: f32,
    /// When blood starts to arrive, and when the letter above is empty.
    pub fed: (f32, f32),
    /// How much of it there will be. One is an ordinary drop.
    pub plenty: f32,
    pub seed: f32,
    pub head: f32,
    /// The upper end of what it leaves behind.
    pub tail: f32,
    speed: f32,
    mass: f32,
}

/// What can be seen of a drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub head: f32,
    pub trail: f32,
}

impl Drop {
    pub fn new(x: f32, foot: f32, fed: (f32, f32), plenty: f32, seed: f32) -> Drop {
        Drop {
            x,
            foot,
            fed,
            plenty,
            seed,
            head: foot,
            tail: foot,
            speed: 0.0,
            mass: 0.0,
        }
    }

    /// Lets it run until `now`, which is `dt` after the last time.
    pub fn run(&mut self, now: f32, dt: f32) {
        if now < self.fed.0 {
            return;
        }
        if now < self.fed.1 {
            self.mass += self.plenty * dt / (self.fed.1 - self.fed.0);
        }
        // It hangs until it is heavy. Heavy drops are much faster than light
        // ones, and the wall is not equally smooth everywhere.
        let heavy = (self.mass - 0.3).max(0.0);
        let wall = 0.75 + 0.45 * cloud(self.seed * 91.0, self.head * 3.1);
        let wanted = 3.4 * heavy * heavy.sqrt() * wall;
        self.speed += (wanted - self.speed) * (1.0 - (-dt * 7.0).exp());
        let way = self.speed * dt;
        self.head += way;
        // What stays on the wall is missing from the drop.
        self.mass = (self.mass - way * 0.26).max(0.0);
        if now > self.fed.1 {
            // What is stuck dries.
            self.mass *= (-dt * 1.1 * ease((now - self.fed.1) / 0.8)).exp();
            // The trail follows, slower where it is long.
            let rest = self.head - self.tail;
            self.tail += rest * (1.0 - (-dt * 1.3 * ease((now - self.fed.1) / 0.5)).exp());
        }
    }

    pub fn shape(&self) -> Shape {
        let size = self.mass.max(0.0).sqrt();
        let run = ((self.head - self.foot) * 4.0).min(1.0);
        Shape {
            head: 0.056 * size * (0.55 + 0.45 * run),
            trail: 0.03 * size.min(1.0) * run,
        }
    }
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_are_measured_from_the_edge() {
        // A square of 6 in the middle of 12.
        let cover: Vec<u8> = (0..144)
            .map(|i| {
                let (x, y) = (i % 12, i / 12);
                u8::from((3..9).contains(&x) && (3..9).contains(&y)) * 255
            })
            .collect();
        let far = distance(&cover, 12);
        let at = |x: usize, y: usize| far[y * 12 + x];
        assert_eq!(at(3, 6), 1.0);
        assert_eq!(at(5, 5), 3.0);
        assert_eq!(at(0, 6), -3.0);
        assert!((at(1, 1) + 8.0_f32.sqrt()).abs() < 1e-5);
    }

    #[test]
    fn softening_keeps_what_there_is() {
        let mut cover = vec![0; 400];
        cover[10 * 20 + 10] = 255;
        let soft = soften(&cover, 20, 1);
        assert!((soft.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        assert!(soft[10 * 20 + 10] > soft[10 * 20 + 12]);
        assert!(soft[10 * 20 + 14].abs() < 1e-6);
    }

    #[test]
    fn a_scrawl_is_one_line_as_long_as_its_word() {
        let path = scrawl("regarder", 3.0, 0.3);
        assert!(path.len() > 200);
        for pair in path.windows(2) {
            let far = (pair[0].x - pair[1].x).hypot(pair[0].y - pair[1].y);
            assert!(far < GRAIN * 2.5, "{far}");
        }
        assert!(path.iter().all(|n| (-0.4..3.5).contains(&n.x)));
        // The g hangs and the d is tall.
        assert!(path.iter().any(|n| n.y > 0.3) && path.iter().any(|n| n.y < -0.7));
        assert!(scrawl("", 1.0, 0.3).is_empty());
    }

    #[test]
    fn pairs_are_near_and_use_the_whole_word() {
        let grid = |n: usize, wide: f32| -> Vec<(f32, f32)> {
            (0..n)
                .map(|i| ((i * 7 % n) as f32 / n as f32 * wide, chance(i)))
                .collect()
        };
        fn chance(i: usize) -> f32 {
            cloud(i as f32 * 1.37, 0.5)
        }
        let (from, to) = (grid(500, 3.0), grid(900, 3.0));
        let found = pair(&from, &to);
        for (a, b) in from.iter().zip(&found) {
            assert!((a.0 - to[*b].0).abs() < 0.4);
        }
        let mut all = found.clone();
        all.sort_unstable();
        all.dedup();
        assert!(all.len() > 450);
        assert_eq!(pair(&from, &[]).len(), 500);
    }

    #[test]
    fn nothing_and_everything_have_no_edge() {
        assert!(distance(&[0; 64], 8).iter().all(|d| *d < -1e4));
        assert!(distance(&[255; 64], 8).iter().all(|d| *d > 1e4));
    }

    #[test]
    fn drops_hang_then_fall_and_never_climb() {
        let fall = |plenty: f32, step: f32| {
            let mut drop = Drop::new(0.0, 1.0, (0.2, 0.8), plenty, 0.4);
            let mut now = 0.0;
            while now < 5.0 {
                now += step;
                let before = drop;
                drop.run(now, step);
                assert!(drop.head >= before.head && drop.tail >= before.tail);
                assert!(drop.tail <= drop.head);
                if now < 0.3 {
                    assert!(drop.head < 1.01);
                }
            }
            drop
        };
        let (small, large) = (fall(0.6, 1.0 / 120.0), fall(1.2, 1.0 / 120.0));
        assert!(small.head > 1.0 && large.head > small.head + 0.3);
        // In the end it is dry.
        assert!(large.shape().head < 0.06);
        assert!(large.head - large.tail < 0.3);
    }

    #[test]
    fn clouds_have_no_steps() {
        for i in 0..1000 {
            let x = i as f32 * 0.037;
            let step = (cloud(x, 2.3) - cloud(x + 0.001, 2.3)).abs();
            assert!(step < 0.01 && cloud(x, 2.3).abs() <= 1.0);
        }
    }
}
