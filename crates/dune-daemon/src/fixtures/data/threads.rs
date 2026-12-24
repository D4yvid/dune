use dune_proto::model::channel::{Message, MessagePart, Thread, ThreadKind, ToolStatus};

use super::{BASE_MS, FUZZ_THREAD, NGINX_THREAD, PROJECT, WA_THREAD, names, text};

fn part_text(value: &str) -> MessagePart {
    MessagePart::Text { text: text(value) }
}

fn mention(agent: &str) -> MessagePart {
    MessagePart::Mention { agent: text(agent) }
}

fn message(n: u32, thread: &str, author: &str, minute: u64, parts: Vec<MessagePart>) -> Message {
    Message {
        id: format!("msg-{n:03}"),
        thread_id: text(thread),
        author: text(author),
        at: BASE_MS + minute * 60_000,
        parts,
        seen_by: Vec::new(),
    }
}

fn thread(id: &str, project: &str, title: &str, kind: ThreadKind, who: &[&str]) -> Thread {
    Thread {
        id: text(id),
        project_id: text(project),
        title: text(title),
        kind,
        parent: None,
        participants: names(who),
    }
}

pub(super) fn threads_and_messages() -> (Vec<Thread>, Vec<Message>) {
    let threads = vec![
        thread(
            WA_THREAD,
            PROJECT,
            "WA login flow",
            ThreadKind::Feature,
            &[
                "Pearl", "CEO", "CTO", "Tony", "Saul", "Mark", "Leo", "Owen", "Hugo",
            ],
        ),
        thread(
            NGINX_THREAD,
            "infra",
            "nginx rate limit",
            ThreadKind::Feature,
            &["Pearl"],
        ),
        thread(
            FUZZ_THREAD,
            "dune",
            "fuzz adb bridge",
            ThreadKind::Feature,
            &["Pearl", "Leo"],
        ),
    ];

    (threads, messages())
}

fn messages() -> Vec<Message> {
    let mut all = wa_login_messages();

    all.extend([
        message(
            8,
            NGINX_THREAD,
            "Pearl",
            3,
            vec![
                part_text("Deploy to prod: reload nginx with the new rate-limit config."),
                MessagePart::Approval {
                    title: text("Deploy to prod"),
                    summary: text("Reload nginx on prod with the new rate-limit config."),
                    doc: None,
                },
            ],
        ),
        message(
            9,
            FUZZ_THREAD,
            "Pearl",
            4,
            vec![
                part_text("Merge ready: tests green, pentest 0 findings, improver 1 note."),
                MessagePart::Approval {
                    title: text("Merge ready"),
                    summary: text("fuzz adb bridge is ready to merge."),
                    doc: None,
                },
            ],
        ),
    ]);

    all
}

fn wa_login_messages() -> Vec<Message> {
    let mut first = message(
        1,
        WA_THREAD,
        "Pearl",
        0,
        vec![
            part_text("New task from you: WA login flow. "),
            mention("CEO"),
            part_text(" explain value, "),
            mention("CTO"),
            part_text(" risks, "),
            mention("Tony"),
            part_text(" map the login classes."),
        ],
    );

    first.seen_by = names(&["CEO", "CTO", "Tony", "Saul", "Mark"]);

    vec![
        first,
        message(
            2,
            WA_THREAD,
            "CEO",
            2,
            vec![part_text(
                "In plain words: users log in once and the device stays linked. \
                 Good for retention. Go.",
            )],
        ),
        message(
            3,
            WA_THREAD,
            "CTO",
            3,
            vec![part_text(
                "Risk: session tokens stored on disk in clear. Needs Android Keystore. \
                 Cost: +1 day.",
            )],
        ),
        message(
            4,
            WA_THREAD,
            "Tony",
            9,
            vec![
                part_text("Found it. Renamed in the graph:"),
                MessagePart::ToolCall {
                    name: text("codegraph.rename"),
                    summary: text("a.b.c -> LoginManager, a.b.d -> TokenStore (exact, 31 refs)"),
                    status: ToolStatus::Done,
                },
            ],
        ),
        message(
            5,
            WA_THREAD,
            "Saul",
            17,
            vec![
                mention("Pearl"),
                part_text(" plan v2 ok after the Keystore change. Improver left 2 notes."),
            ],
        ),
        message(
            6,
            WA_THREAD,
            "Pearl",
            19,
            vec![
                part_text("Plan ready for you."),
                MessagePart::Approval {
                    title: text("plan v2: WA login flow"),
                    summary: text(
                        "4 devs, 4 pentesters, est. 2 days. CEO ok, CTO ok (Keystore), \
                         Saul ok, improver: 2 notes.",
                    ),
                    doc: Some(text("plan-v2-wa-login")),
                },
            ],
        ),
        message(
            7,
            WA_THREAD,
            "Mark",
            20,
            vec![
                part_text("Prepping the worktree while we wait. "),
                mention("Leo"),
                part_text(" take the fuzz harness?"),
                MessagePart::ToolCall {
                    name: text("run_task"),
                    summary: text("build on build-box, queued 1/2"),
                    status: ToolStatus::Running,
                },
            ],
        ),
    ]
}
