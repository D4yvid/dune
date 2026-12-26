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

/// Output names Nix appends to a store path name (`<hash>-<name>-<version>-man`). A path that
/// ends with one is another output of the package, not the one that names the version.
const OUTPUT_SUFFIXES: [&str; 8] = ["man", "doc", "dev", "lib", "bin", "info", "devdoc", "out"];

/// The version of the first store path `/nix/store/<hash>-<element>-<version>` that has the
/// shape and is not another output of the package: the version starts with a digit and the name
/// does not end with an output suffix. `None` when no store path qualifies.
fn version(element: &str, value: &Value) -> Option<String> {
    let paths = value.get("storePaths")?.as_array()?;

    paths
        .iter()
        .filter_map(Value::as_str)
        .filter_map(|path| path.rsplit('/').next())
        .filter_map(|name| name.split_once('-'))
        .filter_map(|(_, name)| name.strip_prefix(element)?.strip_prefix('-'))
        .find(|version| is_version(version))
        .map(str::to_owned)
}

fn is_version(version: &str) -> bool {
    let suffixed = version
        .rsplit_once('-')
        .is_some_and(|(_, last)| OUTPUT_SUFFIXES.contains(&last));

    version.starts_with(|c: char| c.is_ascii_digit()) && !suffixed
}
