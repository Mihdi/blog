You reached this page by falling through a door. Behind it was a room, and in the room was a smaller room, and so on. If you keep falling you will come back to the first one, and it will be the right size.

## The arithmetic of a door

A door makes the next room smaller, turns it, and moves it. In the plane that is one multiplication and one addition:

$$
f(z) = a z + b, \qquad a, b \in \mathbb{C}
$$

where $|a|$ is how much smaller, and $\arg a$ is how far it turns. Exactly one point does not move at all[^fixed]:

$$
z^\ast = \frac{b}{1 - a}
$$

[^fixed]: As long as $a \neq 1$. A door that changes nothing is called an opening.

To stand *halfway* through the door, apply half of $f$. That sounds like nonsense, but around $z^\ast$ it is only a power: $f^{t}(z) = a^{t}(z - z^\ast) + z^\ast$. As $t$ grows, you follow a logarithmic spiral.

## Closing the loop

There are $n$ rooms, and door number $n$ opens on room number one. Nothing in the geometry objects. ==Smaller is only a direction.==
