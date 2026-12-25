//! The harness rule every agent gets (DESIGN §12): sign each commit with an `Agent-used:` trailer.

/// The project part of the trailer for a session without a project.
const HOME: &str = "home";

/// The rule for the agent `profile_name` in `session_id`. Until named agents exist, the agent is
/// named after its engine profile and identified by its session; a projectless session uses
/// `home` as its project.
pub fn instructions(profile_name: &str, project_id: Option<&str>, session_id: &str) -> String {
    let project = project_id.unwrap_or(HOME);
    let agent = format!("{profile_name} <{project}:{session_id}>");

    format!(
        "dune harness rule: end every git commit message you write with the trailer \
         \"Agent-used: {agent}\". If the message already has an Agent-used: trailer from other \
         agents, append \", {agent}\" to that line instead of adding a second one."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_names_the_profile_the_project_and_the_session() {
        assert_eq!(
            instructions("main", Some("p_1"), "s_2"),
            "dune harness rule: end every git commit message you write with the trailer \
             \"Agent-used: main <p_1:s_2>\". If the message already has an Agent-used: trailer \
             from other agents, append \", main <p_1:s_2>\" to that line instead of adding a \
             second one."
        );
    }

    #[test]
    fn a_projectless_session_signs_as_home() {
        assert!(instructions("main", None, "s_2").contains("\"Agent-used: main <home:s_2>\""));
    }
}
