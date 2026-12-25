use dune_store::{Store, profiles};

use super::*;

fn session(id: &str, project: &str, state: &str) -> sessions::SessionRow {
    sessions::SessionRow {
        id: id.to_owned(),
        project_id: Some(project.to_owned()),
        profile_id: "e1".to_owned(),
        title: String::new(),
        state: state.to_owned(),
        error: None,
        acp_session_id: None,
        resume_token: None,
        holder_socket: None,
        last_applied_seq: 0,
        created_at: 1,
        updated_at: 1,
        mode: "project-root".into(),
        workdir: None,
        branch: None,
        base_branch: None,
        mcp_token_hash: None,
        cut: false,
    }
}

#[test]
fn client_messages_keep_the_end_cut_on_a_char_boundary_and_hide_the_root() {
    let long = format!("failed in /srv/p/a: {}fatal: not found", "é".repeat(600));
    let shown = client_message(&long, Some(Path::new("/srv/p")));

    assert!(shown.len() <= 512);
    assert!(shown.starts_with('…'));
    assert!(shown.ends_with("fatal: not found"));
    assert_eq!(client_message("short", None), "short");
    assert_eq!(
        client_message("in /srv/p/a", Some(Path::new("/srv/p"))),
        "in <projects>/a"
    );
}

#[test]
fn the_root_is_replaced_only_at_a_path_boundary() {
    let root = Some(Path::new("/srv/projects"));

    assert_eq!(
        client_message("x /srv/projects-old/a y", root),
        "x /srv/projects-old/a y"
    );
    assert_eq!(client_message("in /srv/projects", root), "in <projects>");
    assert_eq!(
        client_message("/srv/projects/a and /srv/projects", root),
        "<projects>/a and <projects>"
    );
}

#[tokio::test]
async fn a_pending_project_is_not_listed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| {
            let row = projects::ProjectRow {
                id: "p_x".to_owned(),
                name: "x".to_owned(),
                path: "pending:p_x".to_owned(),
                created_at: 1,
                settings: "{}".to_owned(),
            };

            projects::insert_project(tx, &row)
        })
        .await
        .unwrap();

    assert!(with_counts(&store.reader().unwrap()).unwrap().is_empty());
}

#[tokio::test]
async fn the_list_counts_working_and_waiting_sessions_per_project() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&dir.path().join("dune.db")).unwrap();

    store
        .write(|tx| {
            for name in ["a", "b"] {
                let row = projects::ProjectRow {
                    id: format!("p_{name}"),
                    name: name.to_owned(),
                    path: format!("/work/{name}"),
                    created_at: 1,
                    settings: "{}".to_owned(),
                };

                projects::insert_project(tx, &row)?;
            }

            profiles::insert_profile(
                tx,
                &profiles::ProfileRow {
                    id: "e1".to_owned(),
                    name: "claude".to_owned(),
                    engine: "claude".to_owned(),
                    account: "main".to_owned(),
                    model: None,
                    command: None,
                    created_at: 1,
                },
            )?;

            for (id, project, state) in [
                ("s1", "p_a", "working"),
                ("s2", "p_a", "working"),
                ("s3", "p_a", "waiting_owner"),
                ("s4", "p_a", "idle"),
                ("s5", "p_b", "working"),
            ] {
                sessions::insert_session(tx, &session(id, project, state))?;
            }

            Ok(())
        })
        .await
        .unwrap();

    let reader = store.reader().unwrap();
    let listed = with_counts(&reader).unwrap();
    let counts: Vec<(&str, u32, u32)> = listed
        .iter()
        .map(|p| (p.name.as_str(), p.agents_working, p.pending_for_owner))
        .collect();

    assert_eq!(counts, [("a", 2, 1), ("b", 1, 0)]);
}

#[test]
fn an_empty_root_leaves_the_message_unchanged() {
    let (sent, received) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        let _ = sent.send(client_message("in /a/b", Some(Path::new(""))));
    });

    let shown = received.recv_timeout(std::time::Duration::from_secs(2));

    assert_eq!(shown.as_deref(), Ok("in /a/b"));
}
