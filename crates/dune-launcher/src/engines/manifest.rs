//! The manifest of a Nix profile (`manifest.json`): which elements are installed, and their
//! versions. Pure: it reads text, never the file.

use serde_json::Value;

/// One installed element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub element: String,
    /// The store path name after `<element>-`, when it has that shape.
    pub version: Option<String>,
}

/// The elements of `manifest_json`: an object keyed by element name, or the older array of
/// elements with an `attrPath`. Anything else (not JSON, no `elements`) lists nothing.
pub fn installed(manifest_json: &str) -> Vec<Installed> {
    let Ok(manifest) = serde_json::from_str::<Value>(manifest_json) else {
        return Vec::new();
    };

    match manifest.get("elements") {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(name, element)| item(name, element))
            .collect(),
        Some(Value::Array(list)) => list.iter().filter_map(from_attr_path).collect(),
        _ => Vec::new(),
    }
}

fn from_attr_path(element: &Value) -> Option<Installed> {
    let path = element.get("attrPath")?.as_str()?;
    let name = path.rsplit('.').next().filter(|name| !name.is_empty())?;

    Some(item(name, element))
}

fn item(element: &str, value: &Value) -> Installed {
    Installed {
        element: element.to_owned(),
        version: version(element, value),
    }
}

/// `/nix/store/<hash>-<element>-<version>` gives `<version>`.
fn version(element: &str, value: &Value) -> Option<String> {
    let path = value.get("storePaths")?.as_array()?.first()?.as_str()?;
    let name = path.rsplit('/').next()?;
    let (_, name) = name.split_once('-')?;
    let version = name.strip_prefix(element)?.strip_prefix('-')?;

    (!version.is_empty()).then(|| version.to_owned())
}
