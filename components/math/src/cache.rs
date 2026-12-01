//! A [`Renderer`] that remembers each equation's MathML for the life of the process.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{PoisonError, RwLock};

use errors::{Result, anyhow};

use crate::{Display, Equation, Renderer};

/// Hands only the equations it has not seen to `inner`, each once per batch.
///
/// Failures are not remembered, so a fixed equation renders on the next build.
pub struct Cached<R> {
    inner: R,
    memo: RwLock<Memo>,
}

#[derive(Default)]
struct Memo {
    inline: HashMap<String, String>,
    block: HashMap<String, String>,
}

impl Memo {
    fn of(&self, display: Display) -> &HashMap<String, String> {
        match display {
            Display::Inline => &self.inline,
            Display::Block => &self.block,
        }
    }

    fn of_mut(&mut self, display: Display) -> &mut HashMap<String, String> {
        match display {
            Display::Inline => &mut self.inline,
            Display::Block => &mut self.block,
        }
    }
}

impl<R> Cached<R> {
    pub fn new(inner: R) -> Self {
        Self { inner, memo: RwLock::default() }
    }
}

impl<R: Renderer> Renderer for Cached<R> {
    fn render(&self, equations: &[Equation]) -> Vec<Result<String>> {
        let hits: Vec<Option<String>> = {
            let memo = self.memo.read().unwrap_or_else(PoisonError::into_inner);
            equations.iter().map(|eq| memo.of(eq.display).get(eq.source).cloned()).collect()
        };

        let mut misses = Vec::new();
        let mut slots = HashMap::new();
        for (eq, hit) in equations.iter().zip(&hits) {
            if hit.is_none()
                && let Entry::Vacant(slot) = slots.entry(*eq)
            {
                slot.insert(misses.len());
                misses.push(*eq);
            }
        }
        if misses.is_empty() {
            return hits.into_iter().flatten().map(Ok).collect();
        }

        let fresh = self.inner.render(&misses);
        {
            let mut memo = self.memo.write().unwrap_or_else(PoisonError::into_inner);
            for (eq, result) in misses.iter().zip(&fresh) {
                if let Ok(mathml) = result {
                    memo.of_mut(eq.display).insert(eq.source.to_owned(), mathml.clone());
                }
            }
        }

        equations
            .iter()
            .zip(hits)
            .map(|(eq, hit)| match hit {
                Some(mathml) => Ok(mathml),
                None => match &fresh[slots[eq]] {
                    Ok(mathml) => Ok(mathml.clone()),
                    Err(e) => Err(anyhow!("{e}")),
                },
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use errors::bail;

    use super::*;

    /// Renders `x` as `<x>`, fails on `!`, and records every batch it is handed.
    #[derive(Default)]
    struct Spy(Mutex<Vec<Vec<String>>>);

    impl Renderer for Spy {
        fn render(&self, equations: &[Equation]) -> Vec<Result<String>> {
            self.0.lock().unwrap().push(equations.iter().map(|eq| eq.source.to_owned()).collect());
            equations
                .iter()
                .map(|eq| match eq.source {
                    "!" => bail!("bad"),
                    source => Ok(format!("<{source}>")),
                })
                .collect()
        }
    }

    fn render(cached: &Cached<Spy>, sources: &[&str]) -> Vec<String> {
        let equations: Vec<_> =
            sources.iter().map(|source| Equation { source, display: Display::Inline }).collect();
        cached
            .render(&equations)
            .into_iter()
            .map(|r| r.unwrap_or_else(|e| format!("error: {e}")))
            .collect()
    }

    #[test]
    fn renders_each_new_equation_once() {
        let cached = Cached::new(Spy::default());
        assert_eq!(render(&cached, &["a", "b", "a"]), ["<a>", "<b>", "<a>"]);
        assert_eq!(render(&cached, &["b", "c"]), ["<b>", "<c>"]);
        assert_eq!(render(&cached, &["a", "c"]), ["<a>", "<c>"]);
        assert_eq!(*cached.inner.0.lock().unwrap(), [vec!["a", "b"], vec!["c"]]);
    }

    #[test]
    fn keeps_inline_and_block_apart() {
        let cached = Cached::new(Spy::default());
        render(&cached, &["a"]);
        cached.render(&[Equation { source: "a", display: Display::Block }]);
        assert_eq!(cached.inner.0.lock().unwrap().len(), 2);
    }

    #[test]
    fn retries_failures() {
        let cached = Cached::new(Spy::default());
        assert_eq!(render(&cached, &["!", "!"]), ["error: bad", "error: bad"]);
        render(&cached, &["!"]);
        assert_eq!(*cached.inner.0.lock().unwrap(), [vec!["!"], vec!["!"]]);
    }
}
