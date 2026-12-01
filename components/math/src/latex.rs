//! LaTeX math through `math-core`.

use std::collections::BTreeMap;

use errors::{Result, anyhow};
use math_core::{LatexToMathML, MathCoreConfig, MathDisplay};
use serde::{Deserialize, Serialize};

use crate::{Display, Equation, Renderer};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// Custom commands, by name without the backslash: `RR = '\mathbb{R}'` defines `\RR`.
    pub macros: BTreeMap<String, String>,
}

pub struct Latex(LatexToMathML);

impl Latex {
    pub fn new(options: &Options) -> Result<Self> {
        let macros = options.macros.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        LatexToMathML::new(MathCoreConfig::default(), macros)
            .map(Self)
            .map_err(|e| anyhow!("Invalid macro in `[markdown.math.latex] macros`: {e:?}"))
    }
}

impl Renderer for Latex {
    fn render(&self, equations: &[Equation]) -> Vec<Result<String>> {
        equations
            .iter()
            .map(|eq| {
                self.0
                    .convert_with_local_state(eq.source, eq.display.into())
                    .map(|out| out.mathml)
                    .map_err(|e| anyhow!("Invalid LaTeX math `{}`: {e}", eq.source))
            })
            .collect()
    }
}

impl From<Display> for MathDisplay {
    fn from(display: Display) -> Self {
        match display {
            Display::Inline => Self::Inline,
            Display::Block => Self::Block,
        }
    }
}
