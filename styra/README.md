# Styra

Styra is a local server for Workspaces containing interactive, isolated agent
Sessions, plus a terminal client. A Workspace groups related work against one
host directory. A Session is one durable provider conversation and journal. An
Interaction is the live process/protocol wrapper serving a Session while its
agent is running.

The server uses [Driva](../driva) for deny-by-default isolation and exposes a
JSON API over a Unix socket. The `styra` TUI uses only that API, so
other local tools can create, steer, observe, stop, and replay the same Sessions.

Styra is the interactive counterpart to an [Orka](../orka) attempt: the same
isolation, the same raw-event-journal-as-truth stance, but steered turn by turn
by an operator rather than run to completion against a Linka node.

See [`DESIGN.md`](DESIGN.md) for the architecture and [`TASKS.md`](TASKS.md) for
the implementation plan.

For a compact operational reference covering every CLI option, view, and
keyboard feature, see [`USER_GUIDE.md`](USER_GUIDE.md).

## Usage

Start the server:

```sh
styra-server
```

Then start the TUI in another terminal:

```sh
styra [OPTIONS] [-- PROMPT]
styra shell [--session <ID>]
styra worktrees [--all]
styra clean-worktrees [--all]

  --socket <PATH>      Server socket (default: $XDG_RUNTIME_DIR/styra/styra.sock)
  --standalone         Run the server in this process; no socket, no daemon
  --workspace <DIR>    Host directory mounted writable at its canonical path
  --network            Permit agent networking (providers may default this on)
  --template <NAME>    Layer a Driva execution template onto the sandbox;
                       repeatable, later names win on conflict
  --view [<SESSION>]   Open a captured journal read-only instead of launching;
                       bare, browse sessions in the server's store and pick one
```

Every live Interaction also owns a detached `/bin/sh` in tmux inside the same
Bubblewrap sandbox as its agent. Run `styra shell` to browse live sessions and
attach, or use `styra shell --session <ID>` to attach directly.
From the TUI, press `!` to open that shell in a terminal window of its own.
Which emulator that is comes from the client's configuration, which also says
what a file opens in; both default to `urxvt` (running `nvim` for a file).
Stopping the Interaction ends the agent and tmux but preserves its Session,
journal, and Workspace. The agent remains on its original piped machine
protocol, so shell traffic never enters the raw event journal.

### Standalone mode

`styra --standalone` runs the server inside the TUI process and calls it
directly instead of over the socket, so nothing is bound, nothing is spawned,
and no other client can attach. It needs no `XDG_RUNTIME_DIR`. Its durable state
lives separately at `$XDG_STATE_HOME/styra-standalone` (or
`$HOME/.local/state/styra-standalone`), so standalone and daemon processes can
run concurrently without writing the same metadata. The trade is the daemon's
whole point: standalone Interactions do not outlive the interface, and quitting
ends them. Their journals, Sessions, and Workspaces remain available to later
standalone runs. The store is locked for that lifetime, so a second standalone
process refuses to start until the first exits.

The server accepts `--store <DIR>` and `--socket <PATH>`. By default, durable
Workspaces and Sessions live under `$XDG_STATE_HOME/styra`, or
`$HOME/.local/state/styra`
when `XDG_STATE_HOME` is unset. The socket lives independently at
`$XDG_RUNTIME_DIR/styra/styra.sock`. Default Styra directories use mode `0700`
and the socket uses mode `0600`.

The durable layout is:

```text
workspaces/<WORKSPACE-ID>/
  workspace.json
  worktrees/<SESSION-ID>/     # one linked checkout per interaction, when enabled
  sessions/<SESSION-ID>/
    session.json
    journal.jsonl
    diagnostics.log
```

The store also holds an append-only `actions.jsonl` ledger. Each interaction's
history is available through `Client::interaction_actions(id)` (the
`interaction_actions` wire operation), including after it stops or resumes.
Records preserve the full request, timestamp, affected Session ids, client or
automatic origin, and started/succeeded/failed status. A shared action id links
intent to outcome; a start without an outcome has an unknown result.
Workspace policy edits, including mounts and templates, are linked to the
Workspace's existing Sessions at the time of the edit. Branch actions are
linked to both source and destination. Automatic retries and turn commits are
recorded too. Reads and polling do not create action records.

Request auditing happens before dispatch and uses an exhaustive scope match:
adding a new operation fails to compile until it declares whether it reads
state or which Sessions its action affects. The request itself is serialized,
so new fields need no separate logging code. Intent must be persisted before a
mutation runs. The ledger repairs an incomplete final line left by a crash;
a malformed complete record is reported as an error.

Linked worktrees are off by default. Send a message with `Ctrl+Enter` to
create the Session's branch and worktree as part of that submission. On a
first prompt the Session launches there; later on, or with `Ctrl+W` when there is
no message to send, the existing Session gets its linked worktree and branch
and the interaction is restarted into that checkout — carrying the message,
if there is one — so it is where the agent works and what the footer names
from there on.
When selected and the Workspace's host directory is inside a Git working tree,
Styra discovers that repository on the host and, before that interaction starts,
creates a branch `styra/<SESSION-ID>` checked out at
`worktrees/<SESSION-ID>`. That checkout is the interaction's workspace: Driva
mounts it read-write at `/tmp/styra/workspace` and mounts the repository's
shared Git metadata at its host path, which is what makes the checkout a
working repository. For a Workspace in a subdirectory of its repository, only
that subdirectory of the checkout is writable and the agent starts in it, at
`/tmp/styra/workspace/<SUBDIRECTORY>`; the rest of the checkout is read-only, as
it is when the Session works in the operator's own. This applies to resumed and shared
checkouts too, including older Sessions. The directory the operator works
in is not mounted, so two interactions never share a branch, an index, or an
uncommitted file, and neither shares one with the operator. Resuming an
interaction returns to its own checkout, uncommitted work included. Branching
one gives the new Session a checkout of its own, forked from the source's
branch and named after the same topic: the conversation continues from the
work the source had committed, while its uncommitted files stay with it. A
Workspace outside Git receives none of this. Turning the setting off affects future
launches and does not delete existing worktrees.

`styra worktrees` lists every checkout Styra knows of in the current
Workspace (`--all` for every Workspace) with the Sessions working in each,
including branches whose checkout was cleaned up and directories no Session
records any more. It changes nothing; `styractl worktrees` prints the same as
JSON.

`styra clean-worktrees` deletes the checkouts of Sessions marked completed,
abandoned or sealed whose working trees are clean, and records each such
Session as working on its branch alone; the branch itself is never touched, and
resuming the Session checks it out again in the same place. A checkout holding uncommitted work, or
one a live interaction is still using, is reported and kept. Without `--all`
the pass is scoped to the Workspace covering the current directory.

`workspace.json` also holds the Workspace's standing launch policy: the Driva
templates, extra mounts, network permission, and workspace mount access every
launch there starts from.
When a client associates a Git checkout, its canonical root is stored in the
same metadata. The associated checkout is exposed read-only when mounted
separately from the interaction's workspace, and its `.git` metadata is mounted
writable. Linked worktrees additionally expose
the main checkout and common Git directory at the absolute paths recorded in
their `.git` pointer.
An individual interaction adds its own on top. The details view (`Ctrl+S`) shows
the Workspace and current interaction metadata alongside the effective
sandbox. Before launch it also shows the two policy layers as panes and edits
either one. The arrow keys move focus between the panes, and the
focused pane is the one `w`, `R`, `T`, `m` and `x` change. The workspace
directory itself is mounted read-write in both main and linked worktrees unless
a policy layer sets it read-only with `R`. The server assembles that mount
from the Workspace's host path or the interaction's own checkout. A read-only
workspace still leaves a Git checkout's `.git` metadata writable, so
an agent confined this way can read history without editing the tree. Edits to
the Workspace
pane are stored with the Workspace as they are made, so every client launching
there picks them up; `D` keeps this interaction's own settings as this client's
starting point instead, and `U` moves them up into the Workspace's policy. An
interaction that asks for nothing runs under exactly the Workspace's policy; `I`
makes one ignore it entirely, which is how a single interaction drops a grant the
Workspace makes. An interaction's own settings are recorded with its Session
each time it launches or resumes, so reopening it from any client resumes it
under them, and a branch inherits its source's.

Sessions run on Driva's private root: the base system read-only and nothing
else — no host root, no home. The details view lists it under the mounts,
grouped by the capability that asked for each part. Under those it lists the
two things a mount list cannot say: the *sandbox floor* the backend lays down
on its own — the tmpfs root, `/proc`, `/dev`, the `/tmp` every run gets (which
is where the agent's `HOME` lives), the created working directory — and the
whole environment the agent runs with, each variable under the layer that set
it. Between them the four sections are everything the sandbox holds; `PgDn` and
`PgUp` scroll them when the terminal is too short. The Workspace's `driva.toml` chooses those
capabilities and says what they mean on this host (`driva doctor` reports
whether each works); a selected template adds the ones its command requires.
The agent binary and `tmux` are mounts like everything else, shown as `host
tooling`; state a session needs beyond that (a git identity, a toolchain) is
granted as a mount or a template.

The `rust`, `sbt`, and `elixir` templates provide language environments. The
`elixir` template uses system-installed Elixir and Erlang and grants writable
access to the host's `~/.mix` and `~/.hex` directories. Create those directories
before selecting it (`mkdir -p ~/.mix ~/.hex`); their paths are set explicitly
so Mix and Hex work with the agent's temporary home. Select it with
`--template elixir` or in the Workspace's template picker. Enable networking
when fetching dependencies.

## Socket API

Each connection carries one newline-terminated JSON request and one
newline-terminated JSON response. Requests carry an `operation` tag. Successful responses use
`{"status":"ok","response":...}`; failures use
`{"status":"error","error":"..."}`.

Operations:

| Operation | Data | Result type |
| --- | --- | --- |
| `health` | none | `health` |
| `create_workspace` | host path, optional name, and optional Git repository path | `workspace_created` |
| `list_workspaces` | none | `workspaces` |
| `workspace` | Workspace id | `workspace` |
| `workspace_for_path` | an absolute host directory, the Workspace's own or anywhere beneath it | `workspace_for_path` (the innermost Workspace over it, or null) |
| `rename_workspace` | Workspace id and optional name | `workspace_renamed` |
| `set_workspace_git_repository` | Workspace id and optional Git repository path | `workspace_git_repository_updated` |
| `set_workspace_host_path` | Workspace id and an absolute, existing host directory | `workspace_host_path_updated` (same Workspace, Sessions and policy; later launches run in the new directory) |
| `create_session` | Workspace id, provider/model/effort selection, this launch's own policy, optional message | `session_created` |
| `plan_session` | Workspace id and the same launch inputs, creating nothing | `session_plan` |
| `list_templates` | Workspace id | `templates` |
| `list_models` | none | `models` (every model a session can be launched on, provider by provider and most capable first, each with the reasoning-effort rungs it accepts and the one a launch takes by itself) |
| `resume_session` | Session id and optionally this launch's own policy (omitted keeps the Session's recorded one) | `session_resumed` |
| `convert_session_provider` | Session id | `session_converted` (the same stopped Session with its native transcript converted to the other provider and a provider-change marker in its log) |
| `branch_session` | Session id, optional history cutoff (`at_ms`), history choice (`through_selected` or `selected_only`), optional destination provider and checkout choice (`share_source` or `new_worktree`) | `session_branched` (a new sibling Session seeded with the chosen source history; both Sessions gain a `branch` marker event linking to the other) |
| `rename_session` | Session id and optional name | `session_renamed` |
| `set_session_tags` | Session id and replacement tag list | `session_tags_updated` |
| `list_tags` | none | `tags` |
| `change_workspace_launch` | Workspace id and one standing launch-policy edit | `workspace_launch_updated` |
| `list_sessions` | Workspace id | `stored_sessions` |
| `send_message` | session id and message | `accepted` |
| `updates` | session id and `after` cursor | `updates` |
| `interrupt_interaction` | session id | `accepted` |
| `stop_interaction` | session id | `accepted` |
| `close_interaction` | session id | `accepted` |
| `stored_session` | session id | `stored_session` |
| `shell` | live session id | `shell` (tmux executable and socket) |
| `list_interactions` | none | `interactions` |

The update stream is cursor-based. Clients pass the last observed sequence as
`after`; the response supplies `next`. Repeating a request with the same cursor
is safe, and different clients can observe a session independently. A resumed
Interaction seeds this stream with the Session's stored events and raw records.
The resume response supplies the boundary cursor for the initiating client,
which already rendered that journal; later clients attach from zero and receive
the complete history followed by new provider output.

For example, a shell tool can check the server with `socat`:

```sh
printf '%s\n' '{"operation":"health"}' \
  | socat - UNIX-CONNECT:"$XDG_RUNTIME_DIR/styra/styra.sock"
```

The server and its client interface are the `server` crate in `styra/server`
(library `styra_server`, binary `styra-server`); the `styra` application is the
`tui` crate in `styra/tui`. Terminal ownership and all rendering live in the
separate `styra-ui` crate. The application passes presentation models through
an object-safe `Ui` trait whose methods expose each rendering operation
directly; the Ratatui implementation also supports an in-memory test backend.
Application tests inspect the data passed to `Ui`; renderer tests draw independent
view fixtures. The `renderer` feature in `tui`, `styra-ui`, and `styra-diff` is
on by default for normal builds. With it disabled, view models, navigation, and
application logic compile without Ratatui or the Markdown/syntax renderers.
Run the enforced application test build from the repository root:

```sh
./styra/test-tui-without-renderer.sh
```

The script checks the dependency graph and runs
`cargo test -p tui --lib --no-default-features`. Run renderer tests in a separate
Cargo invocation, since features enabled by another workspace package are additive:

```sh
cargo test -p styra-ui -p styra-diff
cargo check -p tui -p styra-diff --bins
```

`styra/tui/src/main.rs` is a thin binary entry point; application tests live in
its library. UI model modules remain available without the feature, while widget
implementations in `styra/ui/src/*/rendering.rs` and terminal ownership in
`styra/ui/src/terminal.rs` require it.

The checkout diff view (`d`, in the diff pane under the interaction log) is its own crate, `styra-diff` in `styra/diff`,
built on `styra-ui`; its `styra-diff` binary opens the same view over any
repository: `styra-diff [-C DIR] [BASE]` shows the working tree against where
the current branch left `BASE`, or against `HEAD` when no base is given, and
`styra-diff -p FILE` shows a Git-style patch instead (`-` reads it from
standard input: `git show | styra-diff -p -`), opening its files from `DIR`.
The view's keys live in that crate too, so both answer them the same way;
while the view is open in Styra its navigation keys act, and Esc closes it.
`h` opens the checkout diff's commit list, newest first, between the comparison
base and HEAD. `j`/`k` preview only the focused commit's changes, and the up/down
arrows scroll the patch; Enter returns focus to the patch and Tab returns to the list. Select “All
changes”, press Esc, or close the list with `h` to restore the full comparison,
including uncommitted changes. Merge commits show their changes against their
first parent. Supplied patches and snapshot tree baselines have no commit history.
In the diff pane, `D` lets the diff take the whole view, hiding the
interaction log, and `D` again puts it back under the log; `u` switches between the
checkout's diff and the selected turn's: the diff between the snapshots taken as the turn started and ended, or
— a turn without both, or still running — the file changes the agent reported,
with the message that started the turn above it. The turn diff follows the
selection, keeping the view's layout, and has no edit report.
`H` toggles highlighting the selected turn's matching changes within the full
diff, following the selection in either layout. Changes since rewritten or
reverted are not highlighted; ambiguous repeated lines are left unmarked.
With a file selected in the Files view or a file reference highlighted in the
conversation, `d` and `D` jump to its patch. References with a line number jump
to that line when it appears in a changed hunk (including context). If the file
or line has no matching change, a notice explains why and the current view stays open.
`s` toggles unified and side-by-side layouts independently of `l` (combined or
per-file). Each file of the per-file view, like the combined diff, opens where
it was last scrolled to. Side-by-side shows the working tree on the left and the base on the
right, with aligned changes, separate line numbers, and linked scrolling.
`←`/`→` pan both sides while keeping the line numbers fixed. It temporarily
uses unified layout when the patch area is narrower than 81 columns or `r`
hides removals, and restores the requested layout when space or removals return.
Layout changes preserve the source location at the top of the view.
The per-file list uses compact change markers: `A` added, `D` deleted, `M`
edited, `R` moved, `R+` moved with edits, `C` copied, `C+` copied with edits,
and `T` file mode changed. A fixed row above the selected patch explains its
change and shows the source path for moves and copies. Moves are detected
using Git's rename similarity threshold.
`E` in the diff writes an edit report: the server has an agent describe each
file of the diff — its main edits and why. It runs in the background — the footer says so, whatever view is open
— and is kept with the Session, so reopening the diff shows it again. The
interaction's own agent is asked first, as one more turn of its conversation in
a throwaway sandbox: its checkout read-only, and its provider state an overlay,
so the turn is discarded and nothing it writes reaches the host. It is sent
only the paths and their changed-line counts, since it remembers the edits and
can read the rest. Files it leaves undescribed, or every file when the
interaction has no conversation to resume, go to an errand on the cheapest
model, which works from the patches, the interaction's first prompt and the
branch's commit messages. It gets every file in one prompt and answers with Styra's files contract, a line
per file with its path and a short description; only a diff too long for one
prompt is split into batches. Any file a prompt failed or passed over is tried
once more; what still fails is reported with its error. The per-file view shows
the selected file's description above its patch (`e` hides or shows it), noting
when the file has changed since it was described, or why describing it failed.
`o` opens every file's description on one page, in the diff's order, saying
which files the report leaves out. It opens on the file the diff is on; `j`/`k`
(and `g`/`G`) pick a file, keeping it in view, `↑`/`↓` and PgUp/PgDn scroll,
and `Enter` opens the picked file's patch in the per-file view. `p` shows the
picked file's patch in the bottom half of the diff's area, following the
selection, and `J`/`K` scroll it; the page opens with it shown or not as it was
last left. `E` asks for a new report from it, `e` has only the picked file
described again, keeping the other files' descriptions, and `o` or `Esc` closes
it. Like everything the diff shows, the page stays within the diff's area,
inside its frame in the diff pane.
`Enter` (or `V`) in the diff selects lines: a cursor starts on the line at the
top of the patch shown — one file's, or the combined diff — and `j`/`k`,
PgUp/PgDn and `g`/`G` move it instead of the view; `Enter`, `V` or `Esc` leaves.
`f` finds text in the patch's code, marking every match as it is typed and
moving the cursor to the next line with one; `n`/`N` then go to the next and
previous such line, wrapping round, and `Esc` clears the matches before it
leaves line selection. `v` opens the editor at the cursor's line. `i` from the
diff starts a message about what it is on: the per-file view's file, and the cursor's line when lines are selected. The
message box notes that source under the message, and the message is sent with
`Source: path` or `Source: path:line` under it. Sent prompts mark their file
and, in line mode, their line with `●`. Selecting a marked line shows its
prompts in a box beneath the diff; Enter selects the latest matching prompt
in the interaction log. File prompts appear when selecting the file outside
line mode. These markers are restored from the session history.
The Rust wire types are in `styra_server::api`, and the blocking client used by
the TUI is `styra_server::Client`.

The launch picker selects a provider, model, and effort. Providers:

- `codex` — multi-turn session over the codex `app-server` JSON-RPC protocol;
  each submitted message starts a new turn in the same thread.
- `claude` — multi-turn session over Claude Code's bidirectional `stream-json`
  mode; each submitted message starts a new turn in the same session.

Every selection pins a model and an effort, and which efforts are on offer is a
property of the *model*, not of the agent: the picker offers each model crossed
with the rungs that model itself accepts
(`Provider::efforts_for`, from Genta's one model catalog). Codex
passes the rung as `model_reasoning_effort`, Claude Code as `--effort`. The
current codex models take `low` through `max`, the older `gpt-5.5` stops at
`xhigh`; Claude models from Opus 4.7 onwards take `low` through `max`, the 4.6
generation has no `xhigh`, Opus 4.5 stops at `high`, and Sonnet 4.5 and Haiku
4.5 predate the setting entirely — those get a single row naming no rung, and
the status line names no effort. Until an operator saves another choice, new sessions begin on
Codex's declared defaults. The selection is recorded with the session, so stored
state always says which provider, model, and effort ran.

The TUI's start screen — no session launched yet, whether at startup or after a
reset with `S` — picks all three interactively: `L` (or `Ctrl+L` from the message
box) opens a picker listing every launchable `agent:model/effort` triple — for
Claude Code the full ids Anthropic lists as active, so a session records the
exact model it ran on. The list narrows as it is typed at, and every row is a
whole selection, so no row can name a combination an agent would refuse. Applying the choice
saves it in `$XDG_CONFIG_HOME/styra/defaults.json` (or
`$HOME/.config/styra/defaults.json`) and uses it for this and future Styra
starts, until another choice is saved. The first message still starts the
agent. A model outside the current catalog can be retained from stored state,
and the picker carries it as a final row rather than dropping it.

Once a session runs, its status line (every view's top border) names the model
and effort in use: each agent reports what it resolved as it starts a session, so
that report is what is shown. A value that is still only what the selection
asked for (before the agent's report, or Claude Code's effort, which it never
reports) is dimmed.

### Environment for every sandbox

Variables listed under `[environment]` in `$XDG_CONFIG_HOME/styra/config.toml`
(or `$HOME/.config/styra/config.toml`) are set in every interaction's sandbox:

```toml
[environment]
CARGO_TERM_COLOR = "always"
RUSTUP_HOME = "~/.rustup"   # ~ is the host home, as in a template
```

They override the agent profile's own variables and are overridden by a
template selected for the launch. The file is read at each launch, so an edit
applies to the next interaction without restarting the server. The Driva view
lists them under "user config".

### Naming a file to the agent

`Ctrl+F` in the message box opens a path prompt over it. `Tab` completes against
the host filesystem and `Enter` inserts. What is inserted is the path the
*agent* uses, not the one the operator typed: Styra looks the path up in the
session's Driva policy and rewrites it through the mount that carries it, so a
file under the Workspace goes in as its sandbox path rather than its host one.
The path must exist, since a path that is not there cannot be mounted either.

A path no mount carries asks before it is inserted: `r` mounts it readable, `w`
writable, and `n` inserts it without mounting anything. The grant lands in this
interaction's own layer of the launch policy (visible in the details view under
`Ctrl+S`, and movable up to the Workspace with `U`), so like every mount edit it
applies when the Session next launches or resumes. A running interaction's
mounts are fixed for its lifetime, so there the path is inserted with a note
that the sandbox cannot reach it.

While an idle Codex interaction is live, submit `/cd <directory>` in the
message box to change its directory for subsequent turns. Relative paths are
resolved from the Workspace root; absolute paths are accepted only when they
remain inside that Workspace. The Workspace's mount stays unchanged, and
Claude Code interactions currently require a new/resumed interaction instead.

Each profile's agent binary is located on the server's own `PATH` when the
session is created, and the session launches that resolved path: the sandbox
gets a fixed system `PATH`, so a bare name installed under your home (Claude
Code's `~/.local/bin`) would not resolve inside it. An agent that is not
installed fails the `create_session` request with a clear error instead of
dying inside the sandbox.

Two focuses, like vim modes: list focus navigates and folds the event list,
input focus types into the message box. `i` or `Tab` enters input focus; `Esc`
or `Tab` returns to list focus.

`Ctrl+V` first chooses a Workspace, then a Session within it. `v` chooses
among the Workspaces with live Interactions and opens the live list at the
first Interaction of the chosen one. Over the grid it stays on the grid: the
grid narrows to the highlighted Workspace with its cursor on that Workspace's
first tile, Enter keeps it there, and Esc puts the grid back as it was. `V` is
the same list, but of every Workspace with an Interaction the live list would
show under its completion, stopped and tag filters; it always opens the live
list. In either, `Ctrl+N` starts a new Interaction in the highlighted
Workspace. `a` goes directly to
the Session picker for the current Workspace. These only change what the client
views; they never stop an outgoing Interaction. `A` lists all live
Interactions with their Workspace and Session identities; in that list `d`
closes the selected Interaction — the server stops it and forgets it, leaving
the Session as stored history like any other one on disk (navigate with `j`/`k`
or the arrow keys there). `s` stops the current
Interaction while retaining its Session. Sending a new message to a stopped,
ended, or merely-viewed Session resumes it automatically with the provider's
native conversation id: Codex uses `thread/resume`, while Claude Code starts
with `--resume`. Styra preserves the provider's own state directory for this
purpose. If the provider has removed its session—or an older Styra journal
predates native-id capture—the raw journal remains viewable, but resume
returns an error and the message is not lost, ready to retry.

Sessions receive a display name from their first prompt (normalized and
truncated locally; no extra model call is made). In a Session picker, press
`r` to edit that name, or press `Alt+R` from the main interaction event view.
The prompt starts with the current name; `Enter` saves, `Esc` cancels, and
`Ctrl+U` clears the field. Saving an empty value clears the name. Names need
not be unique and never replace the immutable Session id used by the API and
store.
