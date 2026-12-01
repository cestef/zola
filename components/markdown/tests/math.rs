use std::path::Path;

use config::Config;

mod common;

fn config(math: &str) -> Config {
    let mut config =
        Config::parse(&format!("base_url = 'https://getzola.org'\n[markdown.math]\n{math}"))
            .unwrap();
    config.markdown.math.as_mut().unwrap().init(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    config
}

fn render(content: &str, math: &str) -> String {
    common::render_with_config(content, config(math)).unwrap().body
}

fn render_err(content: &str, math: &str) -> String {
    common::render_with_config(content, config(math)).unwrap_err().to_string()
}

#[test]
fn leaves_dollars_alone_without_math() {
    let body = common::render("It costs $5 and $10.").unwrap().body;
    assert_eq!(body, "<p>It costs $5 and $10.</p>\n");
}

#[test]
fn renders_latex() {
    insta::assert_snapshot!(render(
        "Inline $E = mc^2$ and a set $\\{1, \\dots, n\\}$.\n\n$$\n\\begin{pmatrix} 1 & 0 \\\\ 0 & 1 \\end{pmatrix}\n$$",
        "engine = 'latex'",
    ));
}

#[test]
fn renders_latex_macros() {
    let body = render(
        "$\\RR$",
        "engine = 'latex'\n[markdown.math.latex]\nmacros = { RR = '\\mathbb{R}' }",
    );
    assert!(body.contains("ℝ"), "{body}");
}

#[test]
fn reports_latex_errors() {
    let err = render_err("$x$ and $\\frac{1}$", "engine = 'latex'");
    assert!(err.contains("\\frac{1}") && err.contains("my_page.md"), "{err}");
}

#[test]
fn renders_typst() {
    insta::assert_snapshot!(render(
        "Inline $E = m c^2$ and a set ${1, dots, n}$.\n\n$$\nmat(1, 0; 0, 1)\n$$",
        "engine = 'typst'",
    ));
}

#[test]
fn renders_typst_preamble_and_imports() {
    let body = render(
        "$RR$ and $norm(x)$",
        "engine = 'typst'\n[markdown.math.typst]\npreamble = 'tests/math/preamble.typ'",
    );
    assert!(body.contains("ℝ") && body.contains("‖"), "{body}");
}

#[test]
fn renders_math_in_headings_and_footnotes() {
    insta::assert_snapshot!(render(
        "# Euler $e^(i pi)$\n\nSee[^1].\n\n[^1]: Where $i^2 = -1$.",
        "engine = 'typst'",
    ));
}

#[test]
fn reports_typst_errors_on_their_equation() {
    let err = render_err("$x$ and $frac(1$ and $y$", "engine = 'typst'");
    assert!(err.contains("frac(1") && err.contains("my_page.md"), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}

#[test]
fn rejects_typst_packages() {
    let err = render_err("$#import \"@preview/foo:0.1.0\"; x$", "engine = 'typst'");
    assert!(err.contains("not supported"), "{err}");
}

#[test]
fn keeps_the_other_engine_options() {
    let body =
        render("$x$", "engine = 'latex'\n[markdown.math.typst]\npreamble = 'does/not/exist.typ'");
    assert!(body.contains("<math>"), "{body}");
}

#[test]
fn rejects_unknown_engines_and_options() {
    let unknown =
        Config::parse("base_url = 'https://getzola.org'\n[markdown.math]\nengine = 'mathjax'");
    assert!(unknown.unwrap_err().to_string().contains("mathjax"));
    let option = Config::parse(
        "base_url = 'https://getzola.org'\n[markdown.math]\nengine = 'latex'\n[markdown.math.latex]\npreamble = 'x.typ'",
    );
    assert!(option.unwrap_err().to_string().contains("preamble"));
}

#[test]
fn renders_only_on_opted_in_pages() {
    let config = config("engine = 'latex'\nopt_in = true");
    assert!(config.markdown.math_for(None).unwrap().is_none());
    assert!(config.markdown.math_for(Some(true)).unwrap().is_some());
    let body = common::render_with_config("It costs $5 and $10.", config).unwrap().body;
    assert_eq!(body, "<p>It costs $5 and $10.</p>\n");
}

#[test]
fn lets_pages_turn_math_off() {
    let config = config("engine = 'latex'");
    assert!(config.markdown.math_for(Some(false)).unwrap().is_none());
}

#[test]
fn rejects_math_pages_without_an_engine() {
    let config = Config::default_for_test();
    assert!(config.markdown.math_for(Some(false)).unwrap().is_none());
    let err = config.markdown.math_for(Some(true)).unwrap_err().to_string();
    assert!(err.contains("[markdown.math]"), "{err}");
}
