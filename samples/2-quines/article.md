[TOC]

## The trick

A quine is a program that prints its own source. The obvious way fails at once: the text would have to contain itself, and then itself again, and so on until the paper runs out.

The way out is to say something *twice*, once as an order and once as a quotation.

```python
s = 's = %r\nprint(s %% s)'
print(s % s)
```

Cells do the same. DNA is read once to be carried out and once more to be copied, without anyone understanding it.

```mermaid
flowchart LR
    T[Text] -->|carried out| M[Machine]
    T -->|copied| C[Copy of the text]
    M --> N[New machine]
    C --> N
    N -.-> T
```

## Things to try

- [x] Write a program that prints itself
- [x] Write two programs that print each other
- [ ] Write a program that prints this list with the last box ticked

## The other direction

> This sentence has five words.
>
> > This one is quoted by a sentence that has more.
> >
> > > And at the bottom there is only this.

Say $P(n)$ is true when the formula numbered $n$ cannot be proved. Then find the $g$ for which formula $g$ says exactly that about $g$:

$$
G \iff \neg \exists p \; \mathrm{Proof}(p, \ulcorner G \urcorner)
$$

If $G$ can be proved it is false. If it cannot, it is true, and *nobody will ever prove it*. ~~It is a trick.~~ It is a theorem[^g].

[^g]: Kurt Gödel, 1931. He was 25.

<details><summary>Why is there no paradox?</summary>

Because $G$ speaks of *proof*, not of *truth*. The sentence "I am false" bites its own tail. The sentence "I cannot be proved" only looks at it.

</details>

---

Press <kbd>Home</kbd> to begin again.
