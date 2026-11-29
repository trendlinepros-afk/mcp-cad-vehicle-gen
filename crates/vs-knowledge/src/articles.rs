//! Markdown articles embedded at build time from the repository's
//! `knowledge/` folder, with YAML-style front matter.

use serde::Serialize;

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/articles.rs"));
}

#[derive(Debug, Clone, Serialize)]
pub struct Article {
    /// Path-like id, e.g. "hydraulics/cylinders".
    pub id: &'static str,
    pub title: String,
    pub tags: Vec<String>,
    pub applies_to: Vec<String>,
    pub summary: String,
    pub body: &'static str,
}

fn list(v: &str) -> Vec<String> {
    v.trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse(id: &'static str, text: &'static str) -> Article {
    let mut a = Article {
        id,
        title: id.rsplit('/').next().unwrap_or(id).replace('-', " "),
        tags: Vec::new(),
        applies_to: Vec::new(),
        summary: String::new(),
        body: text,
    };
    if let Some(rest) = text.strip_prefix("---") {
        if let Some(end) = rest.find("\n---") {
            for line in rest[..end].lines() {
                let Some((k, v)) = line.split_once(':') else {
                    continue;
                };
                let v = v.trim();
                match k.trim() {
                    "title" => a.title = v.trim_matches('"').to_owned(),
                    "tags" => a.tags = list(v),
                    "applies_to" => a.applies_to = list(v),
                    "summary" => a.summary = v.trim_matches('"').to_owned(),
                    _ => {}
                }
            }
            a.body = rest[end + 4..].trim_start();
        }
    }
    a
}

/// Every article.
pub fn all() -> Vec<Article> {
    embedded::ARTICLES
        .iter()
        .map(|(id, t)| parse(id, t))
        .collect()
}

pub fn get(id: &str) -> Option<Article> {
    embedded::ARTICLES
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(i, t)| parse(i, t))
}

/// Articles that apply to a machine class (plus general ones).
pub fn for_class(class: &str) -> Vec<Article> {
    all()
        .into_iter()
        .filter(|a| a.applies_to.iter().any(|c| c == class || c == "all"))
        .collect()
}

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1)
        .map(|w| w.trim_end_matches('s').to_owned())
        .collect()
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub id: &'static str,
    pub title: String,
    pub summary: String,
    pub score: f64,
    /// The best-matching paragraph, for quick reading.
    pub excerpt: String,
}

/// BM25 search over titles (weighted), tags, summaries and bodies.
pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let q = tokens(query);
    if q.is_empty() {
        return Vec::new();
    }
    let docs = all();
    let doc_tokens: Vec<Vec<String>> = docs
        .iter()
        .map(|a| {
            let mut t = Vec::new();
            for _ in 0..4 {
                t.extend(tokens(&a.title));
                t.extend(a.tags.iter().flat_map(|x| tokens(x)));
            }
            t.extend(tokens(&a.summary));
            t.extend(tokens(a.body));
            t
        })
        .collect();
    let n = docs.len() as f64;
    let avg = doc_tokens.iter().map(|t| t.len()).sum::<usize>() as f64 / n.max(1.0);
    let (k1, b) = (1.4, 0.75);
    let mut hits: Vec<Hit> = docs
        .iter()
        .zip(&doc_tokens)
        .map(|(a, t)| {
            let len = t.len() as f64;
            let score: f64 = q
                .iter()
                .map(|term| {
                    let df = doc_tokens.iter().filter(|d| d.contains(term)).count() as f64;
                    let idf = ((n - df + 0.5) / (df + 0.5) + 1.0).ln();
                    let tf = t.iter().filter(|w| *w == term).count() as f64;
                    idf * tf * (k1 + 1.0) / (tf + k1 * (1.0 - b + b * len / avg))
                })
                .sum();
            let excerpt = a
                .body
                .split("\n\n")
                .max_by_key(|p| {
                    let pt = tokens(p);
                    q.iter()
                        .map(|term| pt.iter().filter(|w| *w == term).count())
                        .sum::<usize>()
                })
                .unwrap_or("")
                .trim()
                .chars()
                .take(400)
                .collect();
            Hit {
                id: a.id,
                title: a.title.clone(),
                summary: a.summary.clone(),
                score,
                excerpt,
            }
        })
        .filter(|h| h.score > 0.0)
        .collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_is_parsed() {
        let a = parse(
            "x/y",
            "---\ntitle: Hydraulic cylinders\ntags: [hydraulics, cylinder]\napplies_to: [excavator]\nsummary: How they push.\n---\n# Body\ntext",
        );
        assert_eq!(a.title, "Hydraulic cylinders");
        assert_eq!(a.tags, ["hydraulics", "cylinder"]);
        assert_eq!(a.applies_to, ["excavator"]);
        assert!(a.body.starts_with("# Body"));
    }

    #[test]
    fn library_is_present_and_searchable() {
        let all = all();
        assert!(all.len() >= 12, "only {} articles", all.len());
        for a in &all {
            assert!(
                !a.title.is_empty() && !a.summary.is_empty(),
                "{} lacks front matter",
                a.id
            );
            assert!(a.body.len() > 1500, "{} is too short", a.id);
        }
        let hits = search("hydraulic cylinder bore rod gland", 3);
        assert!(hits.iter().any(|h| h.id.contains("cylinder")), "{hits:?}");
        let hits = search("bucket linkage H-link dogbone", 5);
        assert!(
            hits.iter()
                .any(|h| h.id.contains("linkage") || h.id.contains("excavator")),
            "{hits:?}"
        );
        assert!(!for_class("dozer").is_empty());
    }
}
