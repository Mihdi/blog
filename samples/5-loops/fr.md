Vous êtes arrivé sur cette page en tombant par une porte. Derrière, il y avait une pièce, et dans la pièce une pièce plus petite, et ainsi de suite. Si vous continuez à tomber, vous reviendrez à la première, et elle sera à la bonne taille.

## L’arithmétique d’une porte

Une porte rétrécit la pièce suivante, la tourne et la déplace. Dans le plan, cela fait une multiplication et une addition :

$$
f(z) = a z + b, \qquad a, b \in \mathbb{C}
$$

où $|a|$ dit de combien elle rétrécit, et $\arg a$ de combien elle tourne. Un seul point ne bouge pas du tout[^fixe] :

$$
z^\ast = \frac{b}{1 - a}
$$

[^fixe]: Tant que $a \neq 1$. Une porte qui ne change rien s’appelle une ouverture.

Pour se tenir *à mi-chemin* de la porte, on applique la moitié de $f$. Cela paraît absurde, mais autour de $z^\ast$ ce n’est qu’une puissance : $f^{t}(z) = a^{t}(z - z^\ast) + z^\ast$. Quand $t$ grandit, on suit une spirale logarithmique.

## Fermer la boucle

Il y a $n$ pièces, et la porte numéro $n$ donne sur la première. La géométrie n’y voit rien à redire. ==Plus petit n’est qu’une direction.==
