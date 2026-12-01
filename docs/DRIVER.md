# Application driver contract

The task board is a disposable stateful reference. The application exposes its
real behavior through starter-engine Session; both transport adapters use Driver.
Normal use requires no model, Python, sockets, or MCP server.

## Discover and exercise

From the workspace root:

```sh
cargo run -p starter-app -- capabilities
cargo run -p starter-app -- script examples/board.jsonl
```

For interactive integration, build once and start target/debug/starter-app driver.
Each UTF-8 JSON line is one request; EOF ends the session. For persistent manual
use, set APP_DATA_DIR to your own private directory. The store acquires a
nonblocking exclusive OS lock for the process lifetime; another writer fails.
A new process starts empty; request load explicitly to restore the saved board.

To try persistence, save a task in an isolated directory and open it in a second
process. The load reply contains the open task “Review” at revision 1.

```sh
board_dir=$(mktemp -d)
APP_DATA_DIR="$board_dir" cargo run -p starter-app -- driver <<'JSON'
{"schema_version":1,"id":1,"action":{"method":"execute","command":{"command":"add","title":"Review"}}}
{"schema_version":1,"id":2,"action":{"method":"save"}}
JSON
APP_DATA_DIR="$board_dir" cargo run -p starter-app -- driver <<'JSON'
{"schema_version":1,"id":1,"action":{"method":"load"}}
JSON
```

Every response has schema_version, id, ok, and either result or error with code
and message. An unparseable request has id=null. Stdout is protocol data. Stderr
contains driver_response events with run_id and ok, never titles or full input.
Process exit is 0 when every request succeeds, 2 if any request fails. Complete
malformed frames receive an error and processing continues. A frame exceeding
256 KiB including its newline receives an error and closes input processing;
the tail is never interpreted as a new command. Output is flushed after each reply.

## Surface

| Method | Inputs | Result and boundary |
| --- | --- | --- |
| discover | none | Version, limits, methods listed once each in any order, and typed command examples |
| execute | command | One edit through Session; domain rejection preserves all state |
| inspect | none | Ordered tasks, next_id, revision, can_undo |
| stats | none | Read-only {total, open, done} counts; changes no state and needs no APP_DATA_DIR |
| capture | none | Snapshot, journal, snapshot_sha256 and application_engine boundary |
| replay | commands | Rebuild from an empty session; commit only if every command succeeds |
| save | none | Persist journal to APP_DATA_DIR/board.json |
| load | none | Validate stored version/checksum, replay, then replace live state |

Commands are add {title}, complete {id}, remove {id}, clear_done {}, undo {} with the
discriminator command. Unknown fields at every request/command level fail admission, including
empty-struct variants. IDs are unsigned integers. Title parsing rejects controls
before trimming, requires 1–120 Unicode scalar values after trimming, and caps
raw input at 512 bytes. A board holds at most 64 tasks; a session journal holds
at most 256 successful commands, including undo. clear_done removes every completed task in one edit and
returns {"removed":[ids ascending]}; with no completed task it fails with
nothing_to_clear and changes nothing. When a command example advertises
`enabled`, the flag says whether that example can execute in the current state.
The clear_done descriptor has enabled=true
only while a task is completed. It never lowers next_id, so removed ids are not
reissued, and one undo restores all of them in place. Undo restores the prior board
and next_id; IDs can therefore be reused after undo. Revision counts successful
journal entries. No command retry deduplication is implied: replay replaces the
session, while repeating add creates another task.

Capture is data returned to the caller, not an arbitrary filesystem-write tool.
It includes user data. Review/redact artifacts before sharing them. The checksum
identifies content and detects accidental corruption; it is not authentication.

## Persistence and recovery

Store writes a bounded versioned journal and checksum to a new file in the same
directory, syncs it, atomically renames it over board.json, then syncs the directory.
A full journal of accepted edits must save and reopen in a new process. The
store's byte limit accounts for the journal length, raw title padding and JSON
escaping. It admits at least 256 KiB for compatibility with existing v1 files.
The driver still limits each incoming request to 256 KiB.
Linux/macOS local filesystems are the supported scope. This does not promise
correctness on every network filesystem or physical survival of every power loss.

An error before replacement leaves the old file intact. If directory sync fails
after replacement, save_uncertain explicitly says the new file is visible but
durability is unconfirmed. Reopen/inspect before deciding whether to retry. Live
state is never rolled back merely because save failed. Unsaved edits remain
unsaved and are lost on process exit.

After an interrupted write, load reads only board.json. Orphan .board-*.tmp files
are ignored, never promoted automatically. They may be removed while no writer
is running. A missing or corrupt primary file is an explicit error; the driver
never silently replaces it with empty state. Loading bad data preserves the live
session. A saved journal keeps schema_version 1 even when it contains clear_done, so a
build older than clear_done fails to load it with invalid_store (unknown command) and
keeps its live session; current builds read every older journal. Tests inject errors before/after replacement and exit a child process
after syncing its staged file, then reopen the last committed state.

APP_DATA_DIR must be private to the operator. The advisory writer lock coordinates
cooperating instances, not hostile filesystem writers. There is no path sandbox,
remote authentication, automatic backup archive, or recovery of unsaved work.

## Adapters for a real product

Keep a small capability-discovery and state-inspection surface beside the real
public execution path. A service can expose a local test driver and real HTTP
requests; a library can use an external consumer; a GUI needs real input and
screenshot capture as well as engine tests. Describe what each test reaches.
Add MCP only when a consumer needs it, as an adapter over the same operations.
The [optional macOS GUI example](../examples/gui/README.md) drives this CLI
from a native window and includes a Computer Use task with an independent
check of the saved board.
