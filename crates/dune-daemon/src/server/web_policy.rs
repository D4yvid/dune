//! Pure rules for the static files: what the browser may cache and which
//! missing paths answer the app shell.

/// The `Cache-Control` value for a successful static response at `path`.
pub(super) fn cache_control(path: &str) -> &'static str {
    if path.starts_with("/_app/immutable/") {
        return "public, max-age=31536000, immutable";
    }

    if matches!(
        path,
        "/" | "/index.html" | "/service-worker.js" | "/manifest.webmanifest" | "/_app/version.json"
    ) {
        return "no-cache";
    }

    "public, max-age=3600"
}

/// True when a missing `path` is a route of the app (its last segment has no
/// extension), so the shell answers it. A missing file never gets the shell.
pub(super) fn falls_back(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or_default();

    !last.contains('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immutable_assets_cache_for_a_year() {
        assert_eq!(
            cache_control("/_app/immutable/chunks/a.js"),
            "public, max-age=31536000, immutable"
        );
    }

    #[test]
    fn the_shell_and_the_worker_are_never_cached() {
        for path in [
            "/",
            "/index.html",
            "/service-worker.js",
            "/manifest.webmanifest",
            "/_app/version.json",
        ] {
            assert_eq!(cache_control(path), "no-cache", "{path}");
        }
    }

    #[test]
    fn other_files_cache_for_an_hour() {
        assert_eq!(cache_control("/favicon.png"), "public, max-age=3600");
        assert_eq!(cache_control("/_app/other/x.js"), "public, max-age=3600");
    }

    #[test]
    fn only_extensionless_paths_fall_back() {
        assert!(falls_back("/p/club/docs"));
        assert!(!falls_back("/_app/immutable/a.js"));
        assert!(!falls_back("/favicon.png"));
    }
}
