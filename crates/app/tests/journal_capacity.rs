#![allow(clippy::unwrap_used, clippy::expect_used)]
use serde_json::{Value, json};
use starter_domain::board::{MAX_RAW_TITLE_BYTES, MAX_TASKS, MAX_TITLE_CHARS};
use starter_engine::MAX_COMMANDS;
use std::{
    fs,
    io::Write,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn run_script(store: &Path, actions: &[Value]) -> Value {
    let script = store.join("requests.jsonl");
    let mut file = fs::File::create(&script).unwrap();
    for (index, action) in actions.iter().enumerate() {
        let request = json!({"schema_version":1,"id":index + 1,"action":action});
        writeln!(file, "{request}").unwrap();
    }
    drop(file);
    let output = Command::new(env!("CARGO_BIN_EXE_starter-app"))
        .arg("script")
        .arg(script)
        .env("APP_DATA_DIR", store)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let replies: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for reply in &replies {
        assert_eq!(reply["ok"], true, "{reply}");
    }
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(replies.len(), actions.len());
    replies.last().unwrap()["result"].clone()
}

#[test]
fn full_journal_with_maximum_titles_reopens_in_a_new_process() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let store =
        std::env::temp_dir().join(format!("starter-journal-{}-{stamp}", std::process::id()));
    fs::create_dir(&store).unwrap();
    let limits = run_script(&store, &[json!({"method":"discover"})])["limits"].clone();
    assert_eq!(limits["tasks"], MAX_TASKS);
    assert_eq!(limits["title_chars"], MAX_TITLE_CHARS);
    assert_eq!(limits["journal_commands"], MAX_COMMANDS);

    // Quotes expand in JSON. Padding is retained in the journal and trimmed on the board.
    let title = "\"".repeat(MAX_TITLE_CHARS.min(MAX_RAW_TITLE_BYTES));
    let raw_title = " ".repeat(MAX_RAW_TITLE_BYTES - title.len()) + &title;
    let mut actions = Vec::new();
    let mut tasks = 0;
    for _ in 0..MAX_COMMANDS {
        // Once full, undo the last add to make room for another maximum-size title.
        let command = if tasks == MAX_TASKS {
            tasks -= 1;
            json!({"command":"undo"})
        } else {
            tasks += 1;
            json!({"command":"add","title":raw_title})
        };
        actions.push(json!({"method":"execute","command":command}));
    }
    actions.push(json!({"method":"save"}));
    assert_eq!(
        run_script(&store, &actions),
        json!({"saved":true,"revision":MAX_COMMANDS})
    );
    let reopened = run_script(&store, &[json!({"method":"load"})]);
    let expected: Vec<_> = (1..=tasks)
        .map(|id| json!({"id":id,"title":title,"done":false}))
        .collect();
    assert_eq!(
        reopened,
        json!({"tasks":expected,"revision":MAX_COMMANDS,"next_id":tasks+1,"can_undo":tasks>0})
    );
    fs::remove_dir_all(store).unwrap();
}
