//! The briefs: the first prompt of the coordinator and of each specialist, and the finish prompt.

pub const COORDINATOR: &str = include_str!("briefs/coordinator.md");
pub const ARCHITECT: &str = include_str!("briefs/architect.md");
pub const DESIGNER: &str = include_str!("briefs/designer.md");
pub const QUALITY: &str = include_str!("briefs/quality.md");
pub const SECURITY: &str = include_str!("briefs/security.md");
pub const DEVELOPER: &str = include_str!("briefs/developer.md");
pub const FINISH: &str = include_str!("briefs/finish.md");

/// The brief of a catalog role.
#[must_use]
pub fn for_role(role: &str) -> Option<&'static str> {
    match role {
        "architect" => Some(ARCHITECT),
        "designer" => Some(DESIGNER),
        "quality" => Some(QUALITY),
        "security" => Some(SECURITY),
        "developer" => Some(DEVELOPER),
        _ => None,
    }
}

/// The first line of the finish brief: what marks a transcript that has the finish prompt.
#[must_use]
pub fn finish_mark() -> &'static str {
    FINISH.lines().next().unwrap_or_default()
}
