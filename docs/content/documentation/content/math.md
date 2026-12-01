+++
title = "Math"
weight = 85
+++

Zola can render math written in your Markdown into [MathML](https://developer.mozilla.org/en-US/docs/Web/MathML)
at build time, so pages need no JavaScript or web fonts to display it.
It is off by default. Turn it on by picking an engine in the [configuration](@/documentation/getting-started/configuration.md):

```toml
[markdown.math]
engine = "latex"
```

The engine decides which language you write between the dollar signs, LaTeX or [Typst](https://typst.app/docs/reference/math/).
The two are not compatible, so switching engines means rewriting the existing math.
Each engine reads its options from its own table, `[markdown.math.latex]` or `[markdown.math.typst]`,
and the one not in use is ignored.

## Writing math

Wrap inline math in single dollar signs and display math in double ones:

```md
Euler's identity, $e^{i\pi} + 1 = 0$, is a special case of:

$$
e^{ix} = \cos x + i \sin x
$$
```

Backslashes inside math are left alone, so `$\{1, \dots, n\}$` and `\\` in a matrix work as written.

Once math is on, a dollar sign that is not math needs escaping: `\$5`.

## Per page

Math renders on every page and section by default.
One that only has prices in it can turn it off in its front matter:

```toml
+++
title = "Pricing"
math = false
+++
```

If few pages have math, flip it around and have them opt in instead:

```toml
[markdown.math]
engine = "latex"
opt_in = true
```

```toml
+++
title = "Elliptic curves"
math = true
+++
```

## LaTeX

The `latex` engine uses [math-core](https://github.com/tmke8/math-core),
which supports most of what [KaTeX](https://katex.org) does.
Define your own commands with `macros`. Arguments are written `#1`, `#2`, ...:

```toml
[markdown.math]
engine = "latex"

[markdown.math.latex]
macros = { RR = '\mathbb{R}', abs = '\left|#1\right|' }
```

## Typst

The `typst` engine compiles the math with Typst's HTML export.
The same equation written in Typst:

```md
$$
e^(i x) = cos x + i sin x
$$
```

A `preamble` file is included before the equations of every page, which is where helpers and `set` rules go.
It can import other files of the site with paths starting at the site root:

```typ
// math.typ
#import "/typst/helpers.typ": norm
#let RR = $bb(R)$
```

```toml
[markdown.math]
engine = "typst"

[markdown.math.typst]
preamble = "math.typ"
```

Packages from Typst Universe are not supported yet.

## Styling

Browsers render MathML with a math font when one is installed.
To pick one, set it in your CSS:

```css
math {
    font-family: "STIX Two Math", math;
}
```
