//! Typst math through Typst's HTML export, which writes equations as MathML.
//!
//! A page's equations compile as one document, one paragraph each, and its top-level
//! `<math>` elements map back to them in order.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use errors::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use typst::diag::{FileError, FileResult, Severity, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Feature, Features, Library, LibraryExt, World};
use typst_html::{HtmlDocument, HtmlElement, HtmlNode, HtmlOptions, tag};

use crate::{Display, Equation, Renderer};

/// How many compiles a memoized result survives unused, as in `typst watch`.
const MEMO_AGE: usize = 10;

/// The warning every HTML export carries while Typst marks it experimental.
const EXPERIMENTAL: &str = "html export is under active development and incomplete";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// A Typst file, relative to the site root, whose content precedes every page's equations.
    pub preamble: Option<PathBuf>,
}

pub struct Typst {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    root: PathBuf,
    preamble: String,
    main: FileId,
}

impl Typst {
    pub fn new(options: &Options, root: &Path) -> Result<Self> {
        let preamble = match &options.preamble {
            Some(path) => fs::read_to_string(root.join(path)).map_err(|e| {
                anyhow!("Failed to read the `[markdown.math.typst] preamble` at {path:?}: {e}")
            })?,
            None => String::new(),
        };
        Ok(Self {
            library: LazyHash::new(
                Library::builder().with_features(Features::from_iter([Feature::Html])).build(),
            ),
            book: LazyHash::new(FontBook::new()),
            root: root.to_path_buf(),
            preamble,
            main: FileId::new(RootedPath::new(
                VirtualRoot::Project,
                VirtualPath::new("__zola_math__.typ").expect("a valid virtual path"),
            )),
        })
    }

    /// Compiles `equations` as one document and returns their MathML, in order.
    fn compile(&self, equations: &[Equation]) -> Result<Vec<String>> {
        let page = Page::new(self, equations);
        let compiled = typst::compile::<HtmlDocument>(&page);
        typst::comemo::evict(MEMO_AGE);
        Diagnostics(&compiled.warnings).log();
        let doc = compiled.output.map_err(|errors| anyhow!("{}", Diagnostics(&errors)))?;

        let mut found = Vec::with_capacity(equations.len());
        Self::collect(doc.root(), &mut found);
        if found.len() != equations.len() {
            bail!(
                "Expected {} equations in Typst's output, found {}",
                equations.len(),
                found.len()
            );
        }
        found.into_iter().map(|math| Self::serialize(&doc, math)).collect()
    }

    /// Pushes the `<math>` elements under `element`, without descending into them.
    fn collect(element: &HtmlElement, found: &mut Vec<HtmlElement>) {
        for node in &element.children {
            if let HtmlNode::Element(child) = node {
                if child.tag == tag::mathml::math {
                    found.push(child.clone());
                } else {
                    Self::collect(child, found);
                }
            }
        }
    }

    /// Serializes one element of `doc` through a bare `<template>` root, which typst-html
    /// needs to write a fragment, then peels that wrapper off.
    fn serialize(doc: &HtmlDocument, math: HtmlElement) -> Result<String> {
        let mut doc = doc.clone();
        *doc.root_mut() =
            HtmlElement::new(tag::template).with_children([HtmlNode::Element(math)].into());
        let html = typst_html::html(&doc, &HtmlOptions { pretty: false })
            .map_err(|errors| anyhow!("{}", Diagnostics(&errors)))?;
        let html = html.trim();
        let html = html.strip_prefix("<!DOCTYPE html>").unwrap_or(html).trim();
        let html = html.strip_prefix("<template>").unwrap_or(html);
        Ok(html.strip_suffix("</template>").unwrap_or(html).to_owned())
    }

    fn path(&self, id: FileId) -> FileResult<PathBuf> {
        match id.get().root() {
            VirtualRoot::Project => {
                id.get().vpath().realize(&self.root).map_err(FileError::Realize)
            }
            VirtualRoot::Package(spec) => Err(FileError::Other(Some(
                format!("Typst packages such as `{spec}` are not supported in math").into(),
            ))),
        }
    }
}

impl Renderer for Typst {
    /// Falls back to one compile per equation when the page fails, so each error lands on
    /// the equation that caused it.
    fn render(&self, equations: &[Equation]) -> Vec<Result<String>> {
        match equations {
            [] => Vec::new(),
            [equation] => vec![
                self.compile(equations)
                    .map(|mut out| out.remove(0))
                    .map_err(|e| anyhow!("Invalid Typst math `{}`: {e}", equation.source)),
            ],
            _ => match self.compile(equations) {
                Ok(out) => out.into_iter().map(Ok).collect(),
                Err(_) => {
                    equations.iter().flat_map(|eq| self.render(std::slice::from_ref(eq))).collect()
                }
            },
        }
    }
}

/// One page's equations as a Typst document.
struct Page<'a> {
    typst: &'a Typst,
    source: Source,
}

impl<'a> Page<'a> {
    fn new(typst: &'a Typst, equations: &[Equation]) -> Self {
        let mut text = typst.preamble.clone();
        for equation in equations {
            text.push_str(&format!("\n\n{}", Markup(equation)));
        }
        Self { typst, source: Source::new(typst.main, text) }
    }
}

impl World for Page<'_> {
    fn library(&self) -> &LazyHash<Library> {
        &self.typst.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.typst.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            return Ok(self.source.clone());
        }
        let path = self.typst.path(id)?;
        let text = fs::read_to_string(&path).map_err(|e| FileError::from_io(e, &path))?;
        Ok(Source::new(id, text))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        let path = self.typst.path(id)?;
        fs::read(&path).map(Bytes::new).map_err(|e| FileError::from_io(e, &path))
    }

    fn font(&self, _: usize) -> Option<Font> {
        None
    }

    fn today(&self, _: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// An equation as Typst markup: `$x$` inline, `$ x $` as a block.
struct Markup<'a>(&'a Equation<'a>);

impl fmt::Display for Markup<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = self.0.source.trim();
        match self.0.display {
            Display::Inline => write!(f, "${source}$"),
            Display::Block => write!(f, "$ {source} $"),
        }
    }
}

struct Diagnostics<'a>(&'a [SourceDiagnostic]);

impl Diagnostics<'_> {
    fn log(&self) {
        for warning in self.0.iter().filter(|d| d.message != EXPERIMENTAL) {
            log::warn!("Typst math: {}", Diagnostic(warning));
        }
    }
}

impl fmt::Display for Diagnostics<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, diagnostic) in self.0.iter().filter(|d| d.severity == Severity::Error).enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{}", Diagnostic(diagnostic))?;
        }
        Ok(())
    }
}

struct Diagnostic<'a>(&'a SourceDiagnostic);

impl fmt::Display for Diagnostic<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.message)?;
        for hint in &self.0.hints {
            write!(f, " (hint: {})", hint.v)?;
        }
        Ok(())
    }
}
