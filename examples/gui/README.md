# Use the task board through a native window

On macOS with the starter's Rust toolchain and Xcode's Swift compiler, run
this command from the repository root.

```sh
GUI_RUN_DIR=$(./examples/gui/run.sh)
```

The launcher opens **Starter Board Example** with a fresh board and prints its
run directory. The app bundle contains the Rust executable built from this
checkout. The window sends edits to its JSON driver. Each edit saves the
journal, and **Reload** starts a new Rust process to read it.

In Codex desktop, use Computer Use to operate the window. In an eligible
interactive Claude Code session on macOS, enable `computer-use` in `/mcp`
and grant the requested macOS permissions. If multiple windows are open, the
app for this run is `$GUI_RUN_DIR/Starter Board Example.app`. [Codex Computer Use](https://openai.com/index/codex-for-almost-everything/) · [Claude Code Computer Use](https://code.claude.com/docs/en/computer-use)

## One task for the agent

> Use Computer Use on Starter Board Example. Enter “Verify the GUI” and click
> **Add task**. Check that the task appears open at revision 1. Click
> **Complete**, then **Reload**. Read the task title, completed count and
> revision from the window. If you cannot operate the window, report which
> step you could verify.

The expected final state is **Verify the GUI**, **1 of 1 completed**,
**Revision 2**. To check the saved result independently from the same shell,
ask the bundled Rust executable to load it.

```sh
printf '%s\n' '{"schema_version":1,"id":1,"action":{"method":"load"}}' | \
  APP_DATA_DIR="$GUI_RUN_DIR/board-data" "$GUI_RUN_DIR/Starter Board Example.app/Contents/MacOS/starter-app" driver
```

The reply should contain task 1 with `"done":true` and `"revision":2`. To
reopen this same board after closing the window, use
`open "$GUI_RUN_DIR/Starter Board Example.app"`.
