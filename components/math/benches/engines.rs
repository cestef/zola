use std::hint::black_box;
use std::path::Path;

use criterion::{BatchSize, Criterion, criterion_group, criterion_main};
use math::{Display, Equation, Math};

const TYPST: [&str; 5] = [
    "E = m c^{n}",
    "lim_(x -> oo) 1/x^{n} = 0",
    "sum_(k=1)^{n} k = (n(n+1))/2",
    "mat(1, {n}; 0, 1)",
    "integral_0^{n} e^(-x^2) dif x",
];
const LATEX: [&str; 5] = [
    r"E = m c^{n}",
    r"\lim_{x \to \infty} \frac{1}{x^{n}} = 0",
    r"\sum_{k=1}^{n} k = \frac{n(n+1)}{2}",
    r"\begin{pmatrix} 1 & {n} \\ 0 & 1 \end{pmatrix}",
    r"\int_0^{n} e^{-x^2} \, dx",
];
const PAGE: usize = 30;

fn math(engine: &str) -> Math {
    let mut math: Math = toml::from_str(&format!("engine = '{engine}'")).unwrap();
    math.init(Path::new(".")).unwrap();
    math
}

/// A page of equations never seen before, since Typst memoizes repeated compiles.
fn page(templates: &[&str; 5], seed: &mut usize) -> Vec<String> {
    *seed += 1;
    (0..PAGE).map(|i| templates[i % 5].replace("{n}", &(*seed * PAGE + i).to_string())).collect()
}

fn equations(sources: &[String]) -> Vec<Equation<'_>> {
    sources
        .iter()
        .enumerate()
        .map(|(i, source)| Equation {
            source,
            display: if i % 2 == 0 { Display::Inline } else { Display::Block },
        })
        .collect()
}

fn bench(c: &mut Criterion) {
    let mut seed = 0;
    let typst = math("typst");
    let latex = math("latex");

    c.bench_function("typst/page", |b| {
        b.iter_batched(
            || page(&TYPST, &mut seed),
            |sources| black_box(typst.render(&equations(&sources))),
            BatchSize::SmallInput,
        )
    });
    c.bench_function("typst/each", |b| {
        b.iter_batched(
            || page(&TYPST, &mut seed),
            |sources| {
                for equation in equations(&sources) {
                    black_box(typst.render(&[equation]).unwrap());
                }
            },
            BatchSize::SmallInput,
        )
    });
    c.bench_function("latex/page", |b| {
        b.iter_batched(
            || page(&LATEX, &mut seed),
            |sources| black_box(latex.render(&equations(&sources))),
            BatchSize::SmallInput,
        )
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
