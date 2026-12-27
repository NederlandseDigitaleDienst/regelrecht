//! The engine a source runs on, from the `$schema` its regelwerken name.
//!
//! `pocs/engines.txt` lists the engines on offer: the one in this image and the
//! engine releases, whose app is served at `/<slug>/<tag>/`.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;

const ENGINES: &str = include_str!("../../../pocs/engines.txt");
const IMAGE: &str = "image";

type Version = [u32; 3];

/// The release a source runs on, or `None` for the engine of this image; an
/// error, for the visitor, when no engine runs the whole source.
pub type Engine = Result<Option<&'static str>, String>;

/// What of a regelwerk decides on the engine.
#[derive(Deserialize)]
struct Head {
    #[serde(rename = "$schema", default)]
    schema: String,
    articles: Vec<Article>,
}

#[derive(Deserialize)]
struct Article {
    machine_readable: Option<IgnoredAny>,
}

fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v')?.split('.').map(|n| n.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

/// `(tag, first, last)` per engine.
fn engines() -> impl Iterator<Item = (&'static str, Version, Version)> {
    ENGINES.lines().filter_map(|line| {
        let mut fields = line.split_whitespace().filter(|_| !line.starts_with('#'));
        let tag = fields.next()?;
        Some((tag, version(fields.next()?)?, version(fields.next()?)?))
    })
}

/// The tags of the releases on offer.
pub fn releases() -> impl Iterator<Item = &'static str> {
    engines().map(|(tag, ..)| tag).filter(|tag| *tag != IMAGE)
}

/// The first engine that runs every executable regelwerk in `files`. One with
/// only text runs on any engine, and so does a source without regelwerken.
pub fn engine_of(files: &BTreeMap<String, String>) -> Engine {
    // One regelwerk per version, to name in the error.
    let mut named: BTreeMap<String, &str> = BTreeMap::new();
    for (path, text) in files {
        // What does not parse is not a regelwerk, or the app itself reports it.
        if let Ok(head) = serde_yaml_ng::from_str::<Head>(text)
            && head.articles.iter().any(|a| a.machine_readable.is_some())
        {
            let schema = head.schema.split('/').rev().nth(1).unwrap_or("onbekend");
            named.entry(schema.into()).or_insert(path);
        }
    }
    let runs = |first, last| {
        let mut versions = named.keys().map(|v| version(v));
        versions.all(|v| v.is_some_and(|v| (first..=last).contains(&v)))
    };
    if let Some((tag, ..)) = engines().find(|(_, first, last)| runs(*first, *last)) {
        return Ok(Some(tag).filter(|tag| *tag != IMAGE));
    }
    let named: Vec<_> = named
        .iter()
        .map(|(v, path)| format!("{v} in {path}"))
        .collect();
    Err(format!(
        "geen aangeboden engine ondersteunt schema {}",
        named.join(" en ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rulework(version: &str) -> String {
        format!(
            "$schema: https://x/schema/{version}/schema.json
articles:
- machine_readable: {{}}
"
        )
    }

    fn engine(versions: &[&str]) -> Engine {
        let files = versions.iter().enumerate();
        engine_of(
            &files
                .map(|(i, v)| (format!("{i}.yaml"), rulework(v)))
                .collect(),
        )
    }

    #[test]
    fn a_source_runs_on_the_engine_that_supports_all_its_versions() {
        assert_eq!(engine(&["v0.10.0"]), Ok(None));
        assert_eq!(engine(&["v0.5.1", "v0.8.25"]), Ok(Some("engine-v0.3.0")));
        for (versions, named) in [
            (
                &["v0.8.25", "v0.10.0"][..],
                "v0.10.0 in 1.yaml en v0.8.25 in 0.yaml",
            ),
            (&["v0.9.0"], "v0.9.0 in 0.yaml"),
            (&["latest"], "latest in 0.yaml"),
        ] {
            let error = engine(versions).unwrap_err();
            assert!(error.ends_with(named), "{error}");
        }
        // Text only: the version does not count.
        let text = rulework("v0.8.25").replace("machine_readable: {}", "text: x");
        let files = [
            ("a.yaml".into(), text),
            ("b.yaml".into(), rulework("v0.10.0")),
        ];
        assert_eq!(engine_of(&files.into()), Ok(None));
    }

    #[test]
    fn every_engine_is_read_and_the_image_runs_up_to_the_newest_schema() {
        let schemas =
            std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../schema")).unwrap();
        let newest = schemas
            .filter_map(|d| version(d.unwrap().file_name().to_str()?))
            .max();
        let image = engines().find(|(tag, ..)| *tag == IMAGE).unwrap();
        assert_eq!(Some(image.2), newest, "pocs/engines.txt");
        // A line that does not parse would drop its engine.
        let lines = ENGINES.lines().filter(|l| !l.starts_with('#'));
        assert_eq!(engines().count(), lines.count());
    }
}
