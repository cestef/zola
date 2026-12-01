//! Server-side rendering of Markdown math (`$...$` and `$$...$$`) into MathML.

#[cfg(any(feature = "latex", feature = "typst"))]
mod cache;
#[cfg(feature = "latex")]
mod latex;
#[cfg(feature = "typst")]
mod typst;

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use errors::{Result, anyhow};
use serde::{Deserialize, Serialize};

#[cfg(any(feature = "latex", feature = "typst"))]
use crate::cache::Cached;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Display {
    Inline,
    Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Equation<'a> {
    pub source: &'a str,
    pub display: Display,
}

/// Turns equations into MathML.
///
/// Takes a whole page's equations at once so an engine can amortize its setup over them,
/// and returns one result per equation, in order.
pub trait Renderer: Send + Sync {
    fn render(&self, equations: &[Equation]) -> Vec<Result<String>>;
}

/// The language written between dollar signs, and the name of its options table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[cfg(feature = "latex")]
    Latex,
    #[cfg(feature = "typst")]
    Typst,
}

/// The `[markdown.math]` section, and the renderer built from it by [`Math::init`].
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Math {
    engine: Engine,
    /// Whether math renders only on pages whose front matter sets `math = true`.
    #[serde(default)]
    opt_in: bool,
    #[cfg(feature = "latex")]
    #[serde(default)]
    latex: latex::Options,
    #[cfg(feature = "typst")]
    #[serde(default)]
    typst: typst::Options,
    #[serde(skip)]
    renderer: Option<Arc<dyn Renderer>>,
}

impl Math {
    /// Builds the renderer, resolving any file the engine reads against the site `root`.
    pub fn init(&mut self, root: &Path) -> Result<()> {
        self.renderer = Some(self.renderer(root)?);
        Ok(())
    }

    #[cfg_attr(not(feature = "typst"), allow(unused_variables))]
    #[cfg_attr(not(any(feature = "latex", feature = "typst")), allow(unreachable_code))]
    fn renderer(&self, root: &Path) -> Result<Arc<dyn Renderer>> {
        Ok(match self.engine {
            #[cfg(feature = "latex")]
            Engine::Latex => Arc::new(Cached::new(latex::Latex::new(&self.latex)?)),
            #[cfg(feature = "typst")]
            Engine::Typst => Arc::new(Cached::new(typst::Typst::new(&self.typst, root)?)),
        })
    }

    /// Whether a page renders math, given what its front matter says.
    pub fn renders(&self, page: Option<bool>) -> bool {
        page.unwrap_or(!self.opt_in)
    }

    pub fn render(&self, equations: &[Equation]) -> Result<Vec<Result<String>>> {
        let renderer = self
            .renderer
            .as_ref()
            .ok_or_else(|| anyhow!("Math was rendered before `Math::init` built its renderer"))?;
        Ok(renderer.render(equations))
    }
}

impl fmt::Debug for Math {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Math").field("engine", &self.engine).finish_non_exhaustive()
    }
}
