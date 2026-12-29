A wallpaper repeats. That is what makes it a wallpaper, and also what makes it calm: once you have understood a hand's width of it you have understood the whole room.

![Blue and white squares with a circle in each](images/squares.png "One rule")
![Three colours in interlocking waves](images/waves.png "The same rule, seen through water")
![Stars and crosses](images/stars.png "Two rules that ignore each other")

There are only 17 ways to do it[^17]. Every tiled floor you have ever stood on, however strange, is one of them.

[^17]: Seventeen *wallpaper groups*, if you only count the symmetries and not the colours. Fedorov proved it in 1891. The craftsmen of the Alhambra did not have the proof, and got on without it.

## A tile and a coin

Take a square with two arcs on it. Throw a coin for each square, and turn it or do not. The arcs always meet, whatever the coin says, because every side is crossed at its middle.

```rust
/// Which way each tile faces. The picture is in the edges, not in here.
fn floor(width: usize, mut coin: impl FnMut() -> bool) -> Vec<char> {
    (0..width * width)
        .map(|_| if coin() { '╱' } else { '╲' })
        .collect()
}
```

The number of different floors grows faster than anything has a right to:

| Side | Tiles | Floors |
|-----:|------:|:-------|
| 2 | 4 | $2^4 = 16$ |
| 5 | 25 | $2^{25} \approx 3.4 \times 10^7$ |
| 10 | 100 | $2^{100} \approx 1.3 \times 10^{30}$ |

> [!TIP]
> The drawings on the walls of this site are made this way. An article without a picture gets one from its own number, and always the same one.

## Disagreeing

It is harder to never repeat than to repeat. ==A pattern that cannot repeat== has to know, at every tile, what all the other tiles are doing.
