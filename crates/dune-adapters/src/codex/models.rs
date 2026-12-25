// Adapted from moe (crates/moe-adapters/src/codex.rs), AGPL-3.0-only.
//! The models Codex offers (`model/list`, or the CLI's own cache), and the one a session runs.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// `model/list` (or `models_cache.json`) → `{currentModelId, availableModels: [{modelId, name}]}`,
/// hidden models left out; the default model is current.
pub(super) fn from_list(list: &Value) -> Value {
    let entries = list["data"]
        .as_array()
        .or_else(|| list["models"].as_array())
        .cloned()
        .unwrap_or_default();

    let mut current = None;
    let models: Vec<Value> = entries
        .iter()
        .filter(|model| model["hidden"] != true && model["visibility"] != "hide")
        .filter_map(|model| {
            let id = model_id(model)?;

            if model["isDefault"] == true || model["is_default"] == true {
                current.get_or_insert_with(|| id.clone());
            }

            let name = model["displayName"]
                .as_str()
                .or_else(|| model["display_name"].as_str())
                .unwrap_or(&id)
                .to_owned();

            Some(json!({"modelId": id, "name": name}))
        })
        .collect();

    let current = current.or_else(|| {
        models
            .first()
            .and_then(|model| model["modelId"].as_str())
            .map(str::to_owned)
    });

    json!({"currentModelId": current, "availableModels": models})
}

fn model_id(model: &Value) -> Option<String> {
    ["model", "slug", "id"]
        .iter()
        .find_map(|key| model[key].as_str())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// The models in `models_cache.json` under the Codex home `home`, when it lists any.
pub(super) fn from_cache(home: &Path) -> Option<Value> {
    let bytes = std::fs::read(home.join("models_cache.json")).ok()?;
    let list: Value = serde_json::from_slice(&bytes).ok()?;
    let models = from_list(&list);

    listed(&models).then_some(models)
}

/// `$CODEX_HOME` (a profile's) when set, else `~/.codex`.
pub(super) fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".codex")))
}

/// Whether `models` lists at least one model.
pub(super) fn listed(models: &Value) -> bool {
    models["availableModels"]
        .as_array()
        .is_some_and(|list| !list.is_empty())
}

/// The session's models with its own pick as current, listed first when Codex does not list
/// it; Codex's default when it has no pick.
pub(super) fn with_current(models: &Value, pick: Option<&str>) -> Value {
    let mut models = if listed(models) {
        models.clone()
    } else {
        json!({"currentModelId": "default", "availableModels": [{"modelId": "default", "name": "Default"}]})
    };

    let Some(pick) = pick else {
        return models;
    };

    models["currentModelId"] = json!(pick);

    if let Some(list) = models["availableModels"].as_array_mut()
        && !list.iter().any(|model| model["modelId"] == pick)
    {
        list.insert(0, json!({"modelId": pick, "name": pick}));
    }

    models
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_drops_hidden_models_and_marks_the_default() {
        let list = json!({"data": [
            {"model": "gpt-a", "displayName": "GPT A", "hidden": false},
            {"model": "gpt-b", "displayName": "GPT B", "isDefault": true},
            {"model": "gpt-old", "hidden": true, "isDefault": true},
            {"model": " "},
        ]});

        assert_eq!(
            from_list(&list),
            json!({"currentModelId": "gpt-b", "availableModels": [
                {"modelId": "gpt-a", "name": "GPT A"},
                {"modelId": "gpt-b", "name": "GPT B"},
            ]})
        );
        assert_eq!(
            from_list(&json!({"models": [{"slug": "s1"}]}))["currentModelId"],
            "s1"
        );
    }

    #[test]
    fn the_cache_is_read_from_the_codex_home() {
        let home = tempfile::tempdir().unwrap();

        assert_eq!(from_cache(home.path()), None);

        std::fs::write(
            home.path().join("models_cache.json"),
            r#"{"models": [{"slug": "gpt-c", "display_name": "GPT C", "visibility": "list"}]}"#,
        )
        .unwrap();

        assert_eq!(
            from_cache(home.path()).unwrap()["availableModels"][0],
            json!({"modelId": "gpt-c", "name": "GPT C"})
        );
    }

    #[test]
    fn the_session_pick_is_current() {
        let models = from_list(&json!({"data": [{"model": "gpt-a"}]}));

        assert_eq!(with_current(&models, None), models);
        assert_eq!(
            with_current(&models, Some("gpt-a"))["availableModels"],
            models["availableModels"]
        );
        assert_eq!(
            with_current(&models, Some("gpt-z"))["availableModels"][0],
            json!({"modelId": "gpt-z", "name": "gpt-z"})
        );
        assert_eq!(
            with_current(&Value::Null, None)["currentModelId"],
            "default"
        );
    }
}
