# Styra design

## Purpose

Styra manages durable Workspaces containing provider-native agent Sessions. A
Session may have one live Interaction: Styra's isolated process/protocol wrapper
around the provider conversation. The terminal application navigates
Workspaces and Sessions, renders a Session's events, and steers its Interaction
when one is live.

Where Orka runs an agent *non-interactively* against a Linka node — one prompt,
run to completion, transcript captured as durable evidence — Styra runs an agent
*interactively*: a live session the operator steers turn by turn while the same
raw event journal is captured. Styra is the interactive counterpart to an Orka
attempt, not a replacement for it.

Styra is a peer of Orka, not a layer above or below it. It depends on Driva to
obtain isolation and on nothing else in the suite. It does not depend on Orka,
Linka, or Nota, and none of them depend on Styra.

```text
Orka  ----> Driva ----> Bubblewrap
Styra ----> Driva ----> Bubblewrap
```

## Scope and non-goals

Styra owns, in its first form:

- durable Workspaces grouping related Sessions against a host directory;
- launching isolated Interactions through Driva;
- the wire protocol spoken to that agent and its decoding into a small, stable
  event vocabulary;
- capturing the raw event journal verbatim as the session's fundamental record;
- a terminal application that lists events, expands and collapses them, and
  sends operator messages to the agent;
- separate Workspace, Session, and Interaction lifecycles.

Styra does **not**, in its first form:

- discover, freeze, or record work in a Linka store (that is Orka's role);
- perform reviews or produce candidates (Orka and Nota);
- implement isolation (Driva);
- interpret which program produced a stream inside Driva (Driva transports
  bytes; Styra owns interpretation, exactly as Orka does).

`F` starts a new Interaction for a stopped Session using the provider's native
resume mechanism. Styra never reconstructs old context into a new prompt.

## Server-client architecture

Styra is split at a versioned, local JSON boundary:

```text
styra TUI ──Unix socket──> styra-server ──> Genta protocol ──> agent
    │                             │
    └──> styra-ui ──> Ratatui    ├──> Driva isolation
other tools ────────────────────> └──> styra-store ──> XDG state directory
```

`styra-server` runs live Interactions and coordinates access to Workspaces and
Sessions. It uses `styra-store` for durable state and replay. The daemon opens
a filesystem store, and the standalone server takes an exclusive lock on its
own store. Tests can pass a `Store` backed by an in-memory implementation of
`styra_store::Backend` to `ServerState::with_store`. This exercises the same
metadata, journal and recovery logic without creating a store directory.

Each socket connection carries one
newline-terminated JSON request and response. Live updates have monotonically
increasing sequence numbers; clients poll with an `after` cursor, which
supports reconnects and multiple independent observers.

The TUI is an ordinary socket client. It owns application state, input bindings,
server effects, and the mapping into presentation models, but never constructs
an `Interaction`, opens a journal, decodes provider traffic, or calls Driva.
The separate `styra-ui` crate owns visual layout, Ratatui widgets, terminal
setup/restoration, input polling, and layout-derived feedback such as scroll
limits. Both the main loop and standalone pickers consume its object-safe `Ui`
trait, whose methods expose rendering operations directly; presentation tests
use the Ratatui implementation with an in-memory backend. Feedback is applied
only after a successful draw, so rendering never mutates `App`. The headless
example uses the same server client. Public wire types live in `api.rs`, the
reusable Rust client in `client.rs`, and server dispatch in `server.rs`.

That boundary is a `Client` method calling `ServerState::handle`, so it does not
have to be a socket. In standalone mode (`styra --standalone`) the client builds
a `ServerState` in its own process and calls `handle` directly: no socket is
bound, no daemon is spawned, nothing is serialized, and no other client can
attach. The client-side rule is unchanged — it still only speaks requests — so
the mode is a transport swap rather than a second architecture. What it gives up
is precisely what the daemon exists for: the server dies with the client, so its
Interactions end when the interface exits. Its durable state lives in a
separate `styra-standalone` store, preventing a concurrently running daemon and
standalone client from mutating the same metadata. Later standalone runs can
reopen those Sessions. An advisory lock held by the in-process server makes the
standalone store single-owner as well. What it gains is a Styra that needs no
runtime directory and no background process.

Each live interaction also has a persistent interactive shell. A hidden broker is
the top-level command inside Bubblewrap: it starts a detached tmux server and
`/bin/sh`, then launches the profile's agent with the inherited protocol
streams unchanged. The tmux socket is created through a private per-session
control bind mount, allowing `styra shell` (or `styra shell --session ID`) to
select and attach from the host
without exposing a host shell inside the sandbox or mixing terminal bytes into
the agent journal. The broker kills tmux when the agent interaction ends.

Durable Workspaces and Sessions default to `$XDG_STATE_HOME/styra` (falling back to
`$HOME/.local/state/styra`). The socket is independent, ephemeral runtime state
at `$XDG_RUNTIME_DIR/styra/styra.sock`. Default Styra directories use mode
`0700`, and the socket uses mode `0600`. This is deliberately a local API: it
has no TCP listener or remote-access configuration.

Standalone durable state instead defaults to
`$XDG_STATE_HOME/styra-standalone` (falling back to
`$HOME/.local/state/styra-standalone`) and is never opened by the default
daemon.

## Ownership and boundaries

- **Driva** owns isolation: mount policy, networking policy, backend selection,
  and connecting the isolated process to the standard streams Styra provides. It
  never interprets the bytes on those streams.
- **Styra server** owns the agent profile (command, wire protocol, how a user message
  is encoded as an input line), the decoding of provider wire events into
  Styra's event vocabulary, and the live interaction lifecycle.
- **Styra store** owns Workspace and Session metadata, journal recording and
  replay, snapshots, action history, quota history, the interaction roster
  and recovery records. Git operations and provider-native transcripts have
  separate backends in the server.
- **Styra clients** own presentation and operator interaction. They consume
  only the JSON API and never receive process or journal handles.

The boundary mirrors Orka's: the provider wire format stops inside Styra. The
rest of the application — the list, the renderer, session state — consumes only
Styra's own event vocabulary, and Driva stays an uninterpreted transport.

Styra deliberately re-derives, rather than imports, the agent-event vocabulary
Orka already has. Orka's `events` and `agent` modules are private and shaped
for a one-shot `exec` run; sharing them would couple two peer applications and
drag a one-shot execution model into an interactive one. The two vocabularies
are kept *aligned* (same event names, same versioned-decoder discipline) so that
a future extraction into a shared, dependency-free crate remains open, but that
extraction is not a prerequisite and is not part of this design.

## Running the agent through Driva

Driva's execution interface already fits an interactive session without change.
`driva::execute` takes an `ExecutionRequest` and an `ExecutionIo { stdin,
stdout, stderr }` whose fields are ordinary `File` handles wired directly to the
child's `Stdio`. Orka passes `/dev/null` for stdin and a file for stdout because
its run is one-shot; the server instead passes the ends of OS pipes:

1. The server creates two pipes: one for the child's stdin, one for its stdout.
   A third file receives stderr as diagnostics, as in Orka.
2. The child's stdin-read end and stdout-write end become the `ExecutionIo`
   handed to `driva::execute`. The server keeps the stdin-write end and the
   stdout-read end.
3. `driva::execute` is called on a dedicated worker thread. It blocks for the
   life of the interaction (the agent process runs until it exits or is stopped),
   which is why it runs off the thread accepting socket requests.
4. A reader thread pulls newline-delimited JSON from the stdout-read end,
   decodes each line, and forwards events to the update collector. Operator
   messages, arriving over the socket, are written by the server as protocol
   input lines to the stdin-write end.
5. Closing the stdin-write end signals end-of-input to the agent; dropping the
   child (interaction stop) tears the interaction down. The worker thread's return value
   carries the exit report.

No change to Driva is required, and this is a deliberate check on Driva's
interface: an interactive, bidirectional session composes from the same
validated-request-plus-streams primitive as a batch run.

Isolation policy follows Orka's proven shape and is owned by Styra's agent
profile: a writable workspace mount, a
writable agent-auth mount, networking enabled for the agent, and everything else
denied. Styra does not invent new isolation concepts; it selects Driva policy.

Sessions launch into Driva's **private root**: a tmpfs carrying the *base
system* read-only (`driva::base` — the named capabilities a program needs to
run at all, resolve users and certificates, resolve host names, and tell the
time) and nothing else. No host root is passed through, so the operator's home
is not in the sandbox at all, and the mount list is the whole of what a session
can reach *of the host*. Anything the agent needs from outside that base is a
mount someone asked for and can see:
the workspace, the Git metadata, the profile's own state directory, a template,
or the operator's own grant.

What the mount list is *not* is the whole of what a session can write. The
isolation backend lays down a floor of its own under every mount — the tmpfs
root the base is bound into, `/proc`, a private `/dev`, the `/tmp` every
execution gets, and the working directory it creates — and most of that floor
is writable, in memory, and discarded when the run ends. It matters because the
agent profiles pin `HOME` to a directory under `/tmp` (`genta::agent`), so an
agent has a complete writable home that no mount row accounts for. The backend
reports that floor (`driva::BwrapIsolation::floor`) from the same list it
builds its invocation from, and the details view shows it under the mounts,
naming the entry the agent's `HOME` actually sits on.

The environment is reported the same way and for the same reason. A sandbox's
environment is cleared before anything is set in it, so what the view lists is
the whole of it rather than a difference against the operator's shell, and each
variable carries the layer that set it: Driva's own `PATH`, a variable a base
capability forwards from the host, the profile's, a template's, or the shell
broker's (`styra_server::interaction::attributed_environment`).

That includes the executables. An agent installed outside the base
(`~/.local/bin/claude`), and the `tmux` behind the session shell, are bound
read-only at their host paths under the `host tooling` layer, resolved from the
profile that is about to be launched (`styra_server::tooling`). A launcher
symlink is bound at both the path the command names and the path it resolves
to, so a tool that finds its runtime next to its real location still works.

Nothing that is not named this way is there. A host `~/.gitconfig`, for
instance, is not mounted, so an agent that commits inside the sandbox needs the
identity granted like anything else — a mount in the launch policy, or git
configuration inside the workspace itself.

Which capabilities a Workspace's sandboxes are built from, and what they mean
on this host, come from the Workspace's own `driva.toml` — the same file its
templates come from. A selected template adds the capabilities its command
requires and can only add: a template states a requirement, configuration
answers it. The details view lists the resolved base under the mounts, grouped
by capability and naming the variables each forwards, so the private root is as
legible as the grants layered on it.

A Styra Workspace is a durable canonical host directory, so its writable mount
and working directory keep that same path inside the sandbox. This preserves
absolute-path tooling and makes provider session state stable for that project.
An interaction given a linked worktree is the exception, and takes the fixed
`/tmp/styra/workspace` layout instead: the checkout it works in lives under the
store at a path that names one Session, which is Styra's business and not
something an agent should read a project's identity from. The root of the
checkout is at that path; a Workspace in a subdirectory of its repository is
mounted writable, and worked in, at the same subdirectory below it, with the
rest of the checkout read-only. The checkout record keeps the subdirectory for replay. Every launch derives
its mount and working directory from the current Workspace, including when
sharing or restoring an older checkout.

Linked worktrees are a separate, durable Workspace capability and are off by
default. The client exposes an always-visible `worktrees: ON/OFF` state and an
explicit `W` toggle. Only enabled Workspaces check an interaction out for
itself; disabling it leaves any worktrees already created untouched.

## The agent profile

A profile is the only agent-specific knowledge in Styra. It defines:

- `command` — the argument vector Driva executes;
- `protocol` — a versioned identity for the wire format, exactly like Orka's
  `AgentProtocol`, selecting both the encoder for outgoing messages and the
  decoder for incoming events;
- `mounts`, `environment`, `network` — the Driva policy the agent needs;
- `message_format` — how an operator message becomes one input line.

### A selection resolves to an internal profile

Styra's user-facing launch concept is genta's structured `Selection`: provider,
model, and effort. All three parts are always present. A selection may not leave
the model or effort to whatever the agent happens to be configured for, because
that configuration is invisible both to Styra and to anyone reading the journal
afterwards. Each provider therefore declares defaults
(`Provider::default_model`, `Provider::default_effort`).

The defaults are declared rather than derived from the front of the catalog, so
reordering the catalog cannot silently move every unpinned launch to another
model. Claude Code's differs from its catalog's lead deliberately: the catalog
starts at `claude-fable-5-1`, priced above the Opus tier, so an operator who named
no model gets `claude-opus-5`. Interactive Codex defaults to `medium`; Claude
Code defaults to `high`. Naming no level therefore applies Styra's declared
provider default explicitly.

Both parts reach each agent its own way — codex as `-c model=…` and
`-c model_reasoning_effort=…` on the process it launches, Claude Code as `--model`
and `--effort`.

Which efforts are *valid* is a property of the model rather than of the agent,
so Genta's catalog states a ladder per model (`Provider::models`, each a
`ModelSpec`), with `Provider::efforts_for`, `default_effort_for`,
`cheapest_effort_for` and `supports_effort` answering per model; Styra keeps no
catalog of its own and reads that one. The
ends differ within a single agent: `xhigh` is a rung on Claude Opus 4.7 and not
on 4.6, `max` is one on `gpt-5.6-sol` and not on `gpt-5.5`, and Sonnet 4.5 and
Haiku 4.5 take no effort setting at all — an empty ladder, which is not the same
thing as a short one. A model none of the tables name falls back to the widest
ladder that agent has: the catalog is not a closed set, and the agent itself is
the authority that will reject a rung it does not have. Two known gaps, both
owned by `genta::agent::Effort`: codex's top rung `ultra` (on `gpt-6-astra`,
`gpt-6-sol`, `gpt-5.6-sol`, `gpt-5.6-terra`) has no variant to spell it, and a
launch cannot yet omit `--effort`, so the empty-ladder models are offered but
an errand never picks one.

The server resolves the structured selection to an internal Genta profile. The
selection itself is persisted in `SessionMeta`, so the model and effort that ran
are available directly during replay. Model ids are free-form strings, not an enum
— the authoritative catalog belongs to the agent, and an id it does not know
fails there rather than being second-guessed here. Genta only suggests a
per-provider list for a picker to offer.

Nothing below this boundary can be partial either: Genta's profile builders take
a model and an effort outright, so no host can construct a profile that leaves
them to the agent. Orka, which has no operator to ask, pins them from its own
configuration (`agent.model` / `agent.effort`, defaulting to the same declared
values) — an attempt's recorded argv has to say what produced the work.

The protocol is versioned: a new wire format, or a new revision of an existing
one, is a new `protocol` variant plus a decoder arm, and the match is
exhaustive, so a missing decoder is a compile error rather than a silent
mis-decode. This is the same discipline as Orka's decoder registry.

### Interactive agent protocols

The session and pipe machinery is genuinely bidirectional and multi-turn: it
holds the agent's stdin open and writes each operator message as it is sent.

The default `codex` profile is multi-turn over the experimental **`app-server`
JSON-RPC protocol** on stdio. This is a stateful wire contract, not a plain
event stream, so it has two cooperating parts:

- the `codex-app-server` `Protocol` variant decodes *notification* lines
  (`thread/started`, `turn/started`, `item/started`, `item/completed`,
  `thread/tokenUsage/updated`, errors) into the event vocabulary — shared by
  live interactions and journal replay; requests and responses decode as `Unknown`
  control traffic, with one exception: the `thread/start` *response* is the only
  place the app-server states the model and reasoning effort the thread resolved
  to, so it decodes to `ThreadStarted` carrying them (recognised by the thread it
  reports rather than by the request id it answers, which belongs to the client
  and not to the wire format). The `thread/started` notification then repeats a
  thread already known, naming neither, so the client suppresses it rather than
  logging a second, less informative session entry;
- an `AppServer` client owns the session state machine: `initialize` →
  `initialized` → `thread/start` for a new Session or `thread/resume` for a
  stopped one → one `turn/start` per operator message. Messages sent before the
  thread is ready are queued and flushed on readiness. The reader thread routes
  every line through this client; the client forwards decoded events and answers
  control traffic.

Token usage arrives as `thread/tokenUsage/updated`, a running thread total
reported after every step within a turn; `turn/completed` is the end-of-turn
signal and carries no figures at all. Only the latter maps to `TurnCompleted`
— flipping the status line to `waiting` between turns — while the former is a
`UsageUpdated` that moves the display without ending anything. Neither figure
an operator wants to read is available from one event: what a turn cost is the
distance between the totals either side of it, and for Claude, which reports
per-turn spend and no total, the total is the turns added up. `UsageTracker`
holds that little state and fills in whichever half the provider left out, so
the end-of-turn row states both. The
server exits on stdin end-of-input, so stopping a session tears it down cleanly.
Threads are started with `approvalPolicy: never` and a `danger-full-access`
inner sandbox: approvals never stall a turn, and real isolation stays Driva's.
Any server-to-client request that does appear is surfaced in the log view
rather than silently dropped.

## Event vocabulary

Styra decodes provider wire events into a small, stable set that the UI
consumes. It is intentionally the same shape as Orka's `AgentEvent`:

- `ThreadStarted { thread_id, model, effort }` — the model and reasoning
  effort are the agent's own report of what the session resolved to, absent
  where it does not name them (Claude Code reports a model but no effort)
- `TurnStarted` / `TurnCompleted { outcome, usage }` — the ending a turn gets
  whether it ran its course or gave up, since every provider says which on the
  line that ends it; reading a failure as an `Error` alone left a failed turn
  with no ending, and a client waiting on one
- `CommandStarted { command }` / `CommandCompleted { command, status,
  exit_code, output }`
- `FileChanged { paths }`
- `ToolStarted { name, detail }` / `ToolCompleted { name, status }`
- `PlanUpdated { text }`
- `AgentMessage { text }`
- `Error { message }` — an error the turn survived, or one reported outside a
  turn; a failure that ended the turn is that turn's `outcome` instead
- `Unknown { wire_type }` — a recognised envelope Styra has no view for; carried
  but not rendered.
- `Malformed { error }` — an undecodable line; kept visible as an error rather
  than dropped.
- `UserMessage { text }` — a Styra-originated event recording what the operator
  sent, so the operator's own turns appear inline in the same list.

Each event renders to a **one-line summary** (for the collapsed list) and a
**detail body** (for the expanded view). The detail body reuses Orka's
presentation-block idea: prose and fenced code become structured blocks with no
embedded terminal escapes, so the renderer adds styling rather than parsing
provider text. Terminal control sequences in provider text are stripped on
decode, as Orka does.

## The raw journal is the session

The fundamental record of a session is an append-only journal of source-tagged
records, one per line: each agent record carries the verbatim line received on
the agent's stdout, and each operator record carries a message the operator
sent. Append order is receive order, so a single ordered file reconstructs the
whole session — agent turns and operator turns interleaved — without a separate
clock. The agent's line is preserved byte-for-byte inside its record, so the
protocol decoder still reads it as the fundamental fact. Nothing rendered or
normalized is written at rest; the list, the summaries, and the detail bodies
are all interpretations produced on demand from the journal — the same stance
Orka takes toward its raw logs.

This is what makes the wishlist's session properties fall out cheaply:

- **Stop without losing context.** Stopping ends the child process; the journal
  remains. The context *is* the journal.
- **View.** Styra can open a journal and replay it into the same list view
  without a live agent.
- **Resume.** A stopped Session starts a new Interaction using the provider's
  native conversation id, appending new traffic to the same Styra journal.
  The raw journal remains independently viewable even if native state is gone.

### Native resume

Both codex and Claude Code implement their own `resume` by replaying a
persisted transcript to reconstruct context, not by restoring literal model
state — so underneath, they aren't fundamentally different from Styra
rendering its journal into a seed message. But operationally, neither expects
its *client* to invent that seed text: each has its own native resume path,
keyed by the same thread/session id genta already captures via
`ThreadStarted`.

- **Codex app-server** exposes a `thread/resume` JSON-RPC method that
  reconstructs the thread's internal context by replaying **codex's own
  rollout file** (`~/.codex/sessions/...`) — storage separate from Styra's
  journal. Genta sends this RPC when reopening a stopped Session.
- **Claude Code** has no equivalent mid-stream RPC; resume is a
  process-launch-time CLI flag (`--resume <session_id>` / `--continue`) that
  reloads Claude's own locally stored transcript before the new process's
  first turn.

Styra hands the freshly spawned agent process *its own*
thread/session id and lets its native resume machinery reconstruct context
from *its own* storage, rather than Styra reconstructing a prompt from *its*
journal. `session.json` stores that provider identity once `ThreadStarted` is
observed. Provider state directories are mounted writable so their native
records survive the sandbox. Sessions without an id, and sessions whose native
record has disappeared, remain viewable but return an error from resume.

Before launching a resumed Interaction, the server seeds its cursor-based
update history from the stored journal and records the resulting boundary.
The client that requested resume already has that journal on screen and starts
polling after the boundary. A later client attaches from cursor zero and
therefore receives the historical events/raw records and then the new native
Interaction updates without a snapshot/poll race or duplicate history.

A structurally different alternative, seen in the `pi.dev` harness: rather
than replaying raw or rendered history, generate a goal-first **recap**
(why the session exists, current state, decisions, relevant files, likely
next action) and seed with that instead of — or once a session gets long,
alongside — the full transcript. Pi can do this because it talks to model
provider APIs directly, so it owns the conversation's message array end to
end; Styra only ever owns a subprocess's text-shaped input. A recap here
would mean Styra itself calling out to a model to summarize before seeding
the new session — a real new capability (an API client, a key, a cost),
not a reshaping of what already exists. It remains deferred.

The durable layout makes ownership explicit:

```text
workspaces/<workspace-id>/
  workspace.json
  worktrees/<session-id>/     # one interaction's linked checkout, when enabled
  sessions/<session-id>/
    session.json
    journal.jsonl
    diagnostics.log
```

`workspace.json` records the Workspace identity, optional display name, host
directory, creation time, and the standing launch policy every Session started
here begins from (see "The sandbox is chosen where it is shown"). A host
directory does not determine identity: separate Workspaces may intentionally
refer to the same checkout.

If the host directory is nested anywhere inside a Git working tree, the server
discovers the checkout and its common metadata before launch. Each such
Workspace owns a durable `worktrees/` parent in its state directory holding one
checkout per interaction. Before the agent starts, Styra runs `git worktree add
-b styra/<name>-<session-id>` from the discovered repository on the host, and
Driva binds the result read-write as the interaction's workspace. The only other
thing it binds is the common Git directory, read-write at the absolute path the
checkout's `.git` file names — a linked checkout carries no history of its own,
so without it Git cannot read the very tree it is looking at. Non-Git
Workspaces receive neither.

The branch carries the Session id because that is the one identifier both
halves already share, and it makes the worktree durable in the same sense the
Session is: a resume asks for the same id and finds the same checkout, with
the uncommitted work a replayed transcript could never restore. In front of
the id goes the interaction's **topic** — what the work is about, as a few
hyphenated words — so `git branch` in the operator's own checkout reads as a
list of tasks rather than a list of timestamps. The topic comes from the
launch's first prompt, summarised by an **errand** (below), and the same answer
also names the Session (see below), so the picker and `git branch` say the same
thing about the same work. Naming can neither fail nor delay a launch — an
errand that cannot run, or does not answer in time, leaves the prompt's own
leading words as the topic — and a launch with no first prompt keeps the bare
id. Creating it
before launch rather than offering the agent a tool is what removes the
question of whether the agent used it: an interaction in an enabled Workspace
is in its own checkout whether or not it knows what a worktree is, and the
operator's own tree is never mounted writable for it to wander into.

Styra does not merge, delete, or rename a branch. What an interaction committed
outlives it on one, which is the point.

The checkout is another matter, because a checkout is a whole copy of the
repository per conversation. `styra clean-worktrees` reclaims the ones that
have nothing left in them: for each Session in scope whose completion state is
not `Active` and whose checkout is clean, `git worktree remove` takes the
directory and the branch stays. The Session's recorded checkout keeps that
branch and loses its path, which is what makes the operation reversible —
resuming such a Session runs `git worktree add <path> <branch>`, deriving the
path from the branch name the two were written from, so the Session comes back
where it was under the name the operator has already seen. Nothing is removed
on a guess: an uncommitted working tree and a still-live interaction are each
reported and left alone, and the pass answers with what happened to every
Session it considered. Reclaiming the space stays an operator's decision — the
pass runs only when they ask for it.

### Errands: what Styra asks an agent for itself

Some of Styra's own work needs a sentence of natural language turned into a few
words. Branch naming is the first case; anything of that shape — summarising,
labelling, classifying — is the same kind of run. An **errand** is that run, as
a type (`errand.rs`), and it is not a small interaction: it has no Session, no
journal, no resume, no update stream, and nothing a client can attach to. It is
a function from a prompt to one string, and it either answers or fails.

Three things define it, and each is a deliberate contrast with an interaction:

- **The cheap tier of the operator's own provider.** An errand runs the agent
  the operator selected, with their credentials, but on that provider's
  `cheapest_model` at its lowest effort — `claude-haiku-4-5-20251001`,
  `gpt-5.6-luna` — and in batch mode (Codex uses `exec`, while Claude closes its
  stream after one prompt). Genta declares the cheap tier separately from
  `default_model` precisely so that routing errands down cannot drag unpinned
  *launches* down with them.
- **Bounded.** Styra runs errands in front of something an operator is waiting
  for, so an errand is killed at twenty seconds through the same cooperative
  Driva termination an operator's stop uses. Every caller must have an answer
  that does not need the errand — for naming, the prompt's own words.
- **The narrowest sandbox Styra builds.** An errand holds nothing of the
  operator's: no workspace, no checkout, no Git metadata, no template, no
  operator mounts, no broker, no tmux. Its policy is three lines — an empty
  tmpfs to stand in (`/tmp/styra/errand`, also its working directory), the
  agent executable, and the provider profile's own credential and state mounts,
  without which the agent cannot authenticate at all. The prompt arrives on
  stdin in the agent's own input format, never as an argument.

That last point is what makes the rest safe. An errand summarises text the
operator pasted, and prompt text is not trustworthy input; the agent's own
launch-time guard rails are off inside a Styra sandbox, as they are for an
interaction, because Styra provides isolation from outside. For an errand that
isolation is total: there is nothing in reach to act on, so the only thing it
can do with a prompt that tries to redirect it is answer badly — and a bad
answer is cut down to a branch topic or discarded.

### Naming the Session itself

A launch that does not carry a name of its own used to be listed by the first
sixty characters of its first prompt, cut mid-sentence with an ellipsis. Since
the topic errand has already read that prompt and said what it is about, the
Session takes the same answer as its name, read as a phrase rather than as a
branch fragment: `Fix flaky checkout test` in the picker beside
`styra/fix-flaky-checkout-test-<id>` in `git branch`. Both come from one
errand, and a Topic is the two renderings of its single answer — which is why
the name is built from the hyphenated fragment rather than from the model's raw
reply: a Session and its branch cannot then drift apart, and nothing unbounded
or unstripped reaches an operator's list.

Precedence keeps the errand from being spent where it would not be read. A name
the client sent wins over the topic, the topic over the prompt's leading words,
and the errand runs only when one of its two readers exists: a Workspace that
makes branches, or a launch with no name of its own. A *fallback* topic — the
prompt's words hyphenated, because the errand could not answer — names the
branch but never the Session, since the prompt as the operator wrote it, with
its capitals and punctuation, is the better of the two to read in a list.

Alongside `journal.jsonl`, one `session.json` is written at session creation:
the owning Workspace plus genta's `SessionMeta` (the structured selection and
wire protocol that launched the Session). Once the provider reports its
conversation id, that id is added to the sidecar for native resume. The journal
itself is agent-agnostic—it stores whatever raw line arrived—so without this
sidecar there is no record of which agent a stored Session came from. `--view`
reads `session.json` and decodes with the protocol it names rather than guessing
from current launch defaults.
Workspace ownership and `session.json` are required; incomplete or flat Session
directories are invalid store entries.

## Terminal interface

The application is a single full-screen view with three regions:

```text
┌───────────────────────────────────────── styra · codex · running ─┐
│  ▸ user     implement the retry backoff and add a test            │
│  ▸ plan     3 steps · 1 done                                      │
│  ▾ command  cargo test                                            │
│      status: completed (exit 0)                                   │
│        ┌─ message ──────────────────────────────────────┐          │
│        │ › _                                           │          │
│        └───────────────────────────────────────────────┘          │
│      test result: ok. 24 passed; 0 failed                         │
│  ▸ files    src/retry.rs, tests/retry.rs                          │
│  ▸ agent    Added exponential backoff capped at 30s; tests pass.  │
│  ▸ usage    in 4.1k · out 900 · cached 2.0k                       │
└───────────────────────────────────────────────────────────────────┘
```

- **Event list (top).** One line per event: a type tag and its one-line summary.
  The list scrolls and auto-follows the tail while the newest entry is selected;
  moving the selection upward pins the view so incoming events do not yank it
  away. `J`/`K` scroll the viewport by ten rendered lines without moving that
  selection, clamping at the bottom with at least five interaction lines visible.
  While anything is scrolled away above, the pane's top border says so on the
  right, `▲ 12 entries above`; it is gone once the first entry is back in full
  view.
- **Message box (center overlay).** A floating single- or multi-line editor.
  Submitting sends the text to the agent (encoded by the profile) and appends a
  `UserMessage` entry to the list.
- **Status line (top border).** Application name, the agent, the model and
  reasoning effort in use, and session state: `not started` (no interaction launched
  yet, awaiting the operator's first message), `running`, `idle` (turn complete,
  agent idle for input), `stopped`, or `ended`/`failed` once the agent process
  exits. Token usage from the latest `TurnCompleted` is shown.

  The model and effort are named in every view, because the agent's name alone
  does not say them, and what runs can differ from what was asked for. Each agent states what it resolved as it starts a session
  (`ThreadStarted`), and that report is what the line shows; until it arrives —
  and for a value the agent never reports, such as Claude Code's effort — the
  line falls back to what the launch asked for and dims it, so what *is* running
  reads differently from what was *requested*. A stored session's selection is
  reconstructed from its metadata without resolving or launching a profile.

### The raw view

The event list is one interpretation of the journal; the journal itself is the
verbatim wire interaction. `r` toggles the top region between the event list and
a **raw view** that shows that interaction undecoded, one wire line per row:
outgoing operator submissions marked `»` and incoming agent lines marked `«`, in
occurrence order. It is the same fact the decoder reads and the journal stores,
shown directly — useful for understanding an `Unknown`/`Malformed` event, or
just watching the protocol.

Each row is truncated to one line rather than wrapped, so the list reads as a
dense timeline instead of a wall of JSON; a side **entry panel** pretty-prints
and syntax-highlights the selected line in full (falling back to the verbatim
text if it does not parse as JSON), so nothing is actually lost to the
truncation. `j`/`k` move the selection one line at a time (`g`/`G` jump to the
first/last line), `PgUp`/`PgDn` scroll the entry panel for a line whose
pretty-printed form overflows it, and the selection tracks the newest line
until the operator moves off the tail.

Entering the raw view focuses the wire line behind whatever entry was
selected in the event list (or the tail, if the list was following it), so
switching views keeps the same point in the session in view rather than
resetting to wherever the raw view was last left. Under `--view` the raw view
is reconstructed from the stored journal, replayed in the same order as the
event list so that correspondence still holds.

### The log view

`l` toggles a **log view** for diagnostics that are neither agent events nor
wire lines: Styra's own notes (launch command, bytes sent, exit code, why a
message was not sent) and the agent's stderr streamed live. Entries are tagged
`info`/`warn`/`error`. The agent's stderr is the usual place a failure explains
itself — a missing credential, a rejected flag, a backend error — so streaming
it here (rather than only persisting it to `diagnostics.log`) is what makes a
session that produces no events diagnosable from inside the interface. The log
view shares the raw view's bottom-anchored scrolling.

### The quota view

`Q` toggles a **quota view**: what the providers have said about how much of
the plan subscription is left. Both interactive agents volunteer these figures
unprompted and in different shapes — Claude sends a `rate_limit_event` naming
one window (`five_hour`) and its reset, adding a `utilization` figure only once
it has something to warn about; Codex reports a percentage for a short and a
long window on an `account/rateLimits/updated` notification, and says nothing
about severity. Genta's decoder keeps neither, so the server reads them off the
verbatim line before anything discards them (`styra_server::quota`).

Reading the verbatim line means tracking what the providers call things, and
Codex renamed all of it — the figures moved out of the token-count notification
they used to ride in, and every field went camelCase (`rateLimits`,
`usedPercent`, `windowDurationMins`, `resetsAt`). Nothing failed when that
happened; the reader simply stopped matching, and no Codex reading reached the
log again. A wire rename that reads as silence is the failure mode this whole
section has to survive, so each field is asked for under every spelling it has
had, and the store is the evidence: a quota log with readings from one provider
only is a bug, not a quiet account.

The figures also go quiet exactly when they matter. Codex reports its
percentages on turns that *run*, so the turn it refuses because the plan is
spent carries none at all — only an `error` notification and a failed
`turn/completed`, both naming `usageLimitExceeded`, which is how a limit hit
could pass the view entirely. Both are read as readings in their own right: an
exhausted window, filed under `plan` because the refusal names none, carrying no
percentage because it states none. So is `rateLimitReachedType`, which Codex
sets on the limits object when the plan is spent rather than filling — an
account out of credits reports its windows as null, so that flag is the only
thing left saying so, and it waits on somebody topping the account up rather
than on the clock. What the refusal's prose carries is the one actionable fact —
when the plan is usable again — and that sentence is kept verbatim as the
reading's detail rather than parsed into a reset moment, because Codex writes it
as local prose ("try again at Sep 9th, 2026 2:01 AM") naming no zone, and a
reset shown as a confidently wrong minute is worse than one quoted as the
provider said it.

Each reading carries the **provider** whose plan it measures and the **moment**
it was seen, and the view leads its rows with both. One log holds every
Interaction's readings and the two providers are separate subscriptions, so a
row that named only its window would be ambiguous about which pool is filling;
and because a reading is a live figure rather than a running total, a 90%
seen an hour ago and one seen a minute ago call for different reactions. Both
that time and the window's reset are shown on the operator's own clock — the
zone comes from the system's tzdata through `localtime_r`, so they read the
same as every other tool on the machine.
Announcements are deduplicated per provider window for the same reason: a
Claude window filling up says nothing about the Codex one, even where the two
happen to be named alike.

The log is **server-wide and kept in the store**. Server-wide because quota
belongs to the account rather than to a session: a reading taken on one
Interaction is what every other Interaction is also spending. Kept because the
figures arrive only when a provider volunteers one, so a daemon that forgot
them on restart would show an empty view until the next turn happened to
produce a reading — precisely when an operator restarting after an exhausted
window most wants to know how long the wait is. `Q` still refreshes the view:
the readings live in the server, and the client holds only what it has been
sent.

Durable is not unbounded. `quota.jsonl` sits beside the workspaces (the
account's quota is no workspace's business) and is rewritten whole and
atomically as readings arrive, having first been trimmed by two rules: nothing
older than a fortnight, since the longest window either provider reports is a
week and a reading from before that describes a window that has turned over
twice; and at most 512 readings, except that the newest reading of each
provider window is never the one dropped, so a session reporting one window
every turn cannot push another window's last known figure out of a log whose
purpose is to say where each of them stands. Age is measured against the newest
reading held rather than the wall clock, so an idle log keeps what it last knew
rather than quietly emptying itself. What is deliberately *not* restored is the
announcement state: a window still sitting at 95% is worth saying once more to
the operator of the new run.

A reading is *announced* rather than merely recorded when a window is nearly
full (the provider's own warning, or past 90% for Codex, which states no
threshold of its own) or has been refused outright. An announcement crosses the
wire as its own `InteractionUpdate::Quota`, so the client decides how to show
it rather than parsing prose out of a log line: Styra puts it in this view, on
the log at `warn` (or `error`, when the window is full), and in a transient
notice, so an operator reading the event list learns their window is filling
without having gone looking. A given window is announced only when its reading
actually changes — status moving, or usage climbing another ten percent — so a
provider that repeats the same warning every turn costs one message, not one
per turn. Every reading is logged either way.

Said once is not said forever, though. A window that reads empty again has
turned over, and the next time it fills is news, so a reading below half the
warning threshold forgets what was announced about that window — and about the
provider's `plan` window with it, since a provider reporting room is a provider
running turns again, which is precisely what its refusal said it would not do.
Only a genuinely empty reading re-arms the announcement: a figure hovering at
88% is the same nearly-full window that was announced already, and re-arming on
that would let it wobble either side of the threshold and repeat itself all
afternoon.

Note that what the providers volunteer is thinner than a quota display would
want: Claude reports no figure at all below 90%, so a permitted window shows
`?` rather than a misleading `0%`, and never names the plan or its credit
balance on the wire. Codex now does name both — `planType`, and a `credits`
object with a balance and a `hasCredits` flag — which a reading does not yet
carry; the flag's consequence is read (a spent account's
`rateLimitReachedType`) but the balance itself is not shown.

### Waiting out a rate limit

A refused window does not merely fill a view: it ends the agent process, and
leaves the Session stopped with the operator's last turn unanswered, however
many hours the wait is. `R` in the quota view is the operator's standing answer
to that for one conversation — **keep at it**: when a window refuses this
Interaction's work, wait the window out and ask it the same turn again.

The waiting is the **server's**, not a client's. A client is not running in
four hours' time, and two clients watching one Session would each have their
own opinion about whether it should come back; the server owns the process the
limit stopped and is the only thing still there when the window turns over. So
`R` sends `SetInteractionAutoRetry` and displays what came back, rather than
holding a local opinion.

Nothing new watches the clock. Every rejection already passes through the quota
log — read off the verbatim line before the decoder drops it — and every
rejection reports the minute its window turns over, so the log is the one place
that can say a window is usable again. `QuotaLog::observe` therefore reports the
rejection a line carried as a fact of its own (which window refused the work,
as opposed to how full it is), and `QuotaLog::resets` hands back the windows
whose moment has come. Each is handed back **once**: the server polls it every
fifteen seconds, and whatever a rejection held back must not be released twice.

The moment is the reported reset **plus three minutes**, because the provider is
the one rounding it and a request landing exactly on the minute is the one most
likely to be refused for being early — an unattended retry that is refused
costs the whole wait again. But it is *now* if the provider says a watched
window is allowing work again, which outranks any reset it predicted earlier. A
rejection naming no reset is recorded and then left alone: a guessed reset would
call a window usable while it is still refusing.

A reset picks up every Interaction that window is holding — refused by it,
stopped by it, and told to keep at it, one question asked of each — and asks it
the turn it was refused in the middle of, **verbatim**, framing included, so a
turn that asked its reply for a shape asks for it again. Both halves of a window
identify it: the providers are separate subscriptions and each reports several
windows, so a Codex hour turning over releases nothing a Claude week is holding.

The setting is stored in `session.json` rather than held on the Interaction
alone, because the retry destroys the thing it is set on: it resumes the Session
as a *new* Interaction, so an answer held only in memory would apply exactly
once — the opposite of what "keep at it" says. A Session that runs into the next
window is therefore waited out again without being asked twice. The resume uses
the Interaction's own half of the launch policy, so the Session comes back in
the sandbox the operator granted this conversation rather than the Workspace's
standing policy alone.

Everything the server does here it says in the Interaction's own update stream —
the wait starting, the window coming back, a resume or a send that failed —
because that is where the operator will read it: in a session that stopped while
they were away.

### The transcript view

`t` toggles a **transcript view**: the current session's decoded events laid
out as plain text through genta's `render_events`, read from the live entries
in memory each frame rather than a stored journal. It exists for operators who
want to skim or copy the whole
conversation as prose instead of navigating the folded event list one entry
at a time. Unlike the raw and log views, it anchors to the *start*: a
transcript reads as a document front-to-back, not a tail-following stream, so
there is no "stays put while scrolled up" logic to speak of — new content
just extends past whatever is already below the viewport.

Claude streams extended thinking as many lines per turn — reasoning prose plus
a running `thinking_tokens` count. They all describe one ongoing thought, so a
consecutive run of them folds into a single list line whose token figure is
rewritten in place; the line only breaks when other work intervenes.

`c` toggles a conversation-only filter in the main event list, hiding tools,
thinking, plans, and lifecycle events while retaining the operator's messages
and the agent's replies. Like the minor-event filter, it does not switch views.
The filter is on by default.

### Two focuses, like vim modes

The wishlist asks to "go in and out of the main view, like vim insert/normal
mode." Styra has two focuses and one key that toggles between them:

- **List focus (normal).** Keys navigate and fold the list. This is the default.
- **Input focus (insert).** Keys type into the message box.

Toggle: `i` (or `Enter` on an empty selection) enters input focus; `Esc` returns
to list focus. `Tab` also toggles, for operators who prefer a single key. The
current focus is shown in the status line and by which region draws the cursor.

### List-focus keys

| Key             | Action                                                      |
| --------------- | ----------------------------------------------------------- |
| `j` / `↓`       | Select next entry                                           |
| `k` / `↑`       | Select previous entry                                       |
| `J` / `K`       | Scroll 10 lines down / up without changing selection       |
| `Space`/`Enter` | Toggle expand/collapse of the selected entry                |
| `C`             | Show only expanded conversation lines                       |
| `zR` / `zM`     | Expand all / collapse all                                   |
| `g` / `G`       | Jump to first / last entry (`G` re-enables tail-follow)     |
| `Ctrl+R`        | Toggle the raw wire view, focused on the selected entry's wire line (in the raw view, `j`/`k`/`g`/`G` select, `PgUp`/`PgDn` scroll the entry panel) |
| `l`             | Toggle the diagnostic log view (same scrolling as the raw view) |
| `t`             | Toggle the rendered transcript view (`j`/`k`/`g`/`G` scroll from the start) |
| `Q`             | Toggle the plan-quota view, refreshing it from the server (`j`/`k` scroll; `R` there sets the rate-limit retry) |
| `i`             | Enter input focus                                           |
| `L`             | Choose launch settings, or the model for the next idle agent turn (and Codex effort) |
| `s`             | Stop the Interaction (keeps the Session and journal)        |
| `F`             | Seed an explicit new Session from this Session's transcript |
| `a`             | Open live Interactions above the event list                  |
| `d`             | Toggle a diff of the Interaction's checkout against the commit its branch started at, with both branches named above it |
| `D`             | Open the same diff in the configured tool, in a new terminal (not in the details view, where `D` saves the launch default) |
| `ctrl-j` / `ctrl-k` | In the Interaction navigator's All-Workspaces mode, jump to the first Interaction of the next / previous Workspace |
| `A`             | Browse Sessions in the current Workspace with a preview     |
| `/`             | In the Session picker, filter by Session name or first prompt (`Esc` abandons) |
| `S`             | Stop the Interaction and return to a blank Session screen   |
| `Ctrl+V`        | Choose a Workspace, then browse its Sessions                |
| `v`             | Jump the live list to a Workspace with live Interactions    |
| `w`             | Choose a Session by the worktree it works in (not in details) |
| `q`             | Quit (prompts if the session is still running)              |

### Input-focus keys

| Key            | Action                                                       |
| -------------- | ------------------------------------------------------------ |
| `Enter`        | Send the message (configurable: `Enter` sends vs. newline)   |
| `Alt+Enter`    | Insert a newline (when `Enter` sends)                        |
| `Ctrl+L`       | Choose launch settings, or the next idle turn's model (and Codex effort) |
| `Ctrl+F`       | Insert a file path, mounting it first if the sandbox lacks it |
| `Esc`          | Return to list focus without sending                         |

#### Naming a file to the agent

`Ctrl+F` opens a path prompt over the message box. `Tab` completes against the
host filesystem, `Enter` accepts, and what is accepted has to exist: a path that
is not there cannot be mounted either, so it is refused here rather than at the
launch that would have carried it.

An accepted path is inserted **in the agent's terms**, not the operator's. The
operator knows host paths; the agent only ever sees the destination its mount
carries, and the two differ whenever a mount renames what it binds — the
workspace itself being the usual case. So the path is looked up in the live (or
planned) Driva policy and rewritten through the innermost mount that carries it,
which is the one whose destination and access actually apply.

A path no mount carries stops for a second question — `r` readable, `w`
writable, `n` insert without mounting — because the alternative is a message
that names something the sandbox has never heard of and a turn spent finding
that out. A grant lands in *this interaction's* layer, never the Workspace's:
the path came up in one message, which is the smallest claim available, and `U`
in the details view moves it up a layer if it turns out to belong to the work.
Like every mount edit it takes effect at the next launch or resume, which the
confirmation says. While an interaction is running its mounts are fixed, so
there is no question to ask: the path is inserted and the limit is stated.

Expansion is per-entry and inline: an expanded entry grows to show its detail
body and pushes later entries down, rather than opening a separate pane. This
keeps a single scrollable column, matching the wishlist's "history a list of
entries which can be expanded inline."

An entry whose detail is large (long command output, a diff) expands to a
bounded height with its own internal scroll while selected, so one noisy command
cannot bury the rest of the session. Rich external viewing of diffs (the
wishlist's "show the diff in two vim buffers") is a later hook: a `FileChanged`
entry can offer to open the change in a configured external viewer against a
temporary worktree, but the first form only summarizes the paths.

### Workspace and Session navigation

`Ctrl+V` opens the Workspace picker. The list is ordered once on entry — Workspaces
holding an Interaction the server still accepts input for first, then the rest
by recent access — and each such row is marked with a green dot and a count
(`2 live`), so where work is in flight is legible directly rather than only
implied by the ordering. The marker refreshes while the picker sits open; the
ordering does not, so a row does not move under the cursor looking at it.

The right-hand pane previews the screen `Enter` leads to: the selected
Workspace's Sessions, listed one line each — provider, name,
age — with live ones carrying the same green dot. Loading a Session list is a
round-trip to the server, so it waits for the cursor to settle (as the Session
picker's conversation preview does) and the pane says `loading…` until it
lands: a Workspace with no Sessions and an unread one must not read the same.

Choosing a Workspace that holds live Interactions skips the Session picker
entirely and takes the same path as `v`: the live Interactions list opens with
its cursor on that Workspace's first entry, which loads as a j/k step would.
The green dot the row carried is what `Enter` then acts on, and the rest of that
Workspace's live work is on screen rather than a second picker away.

Entering a Workspace at startup lands on live work too, whether it was picked
from that list or found by the current directory: the first live Interaction —
one waiting on the operator outranking one mid-turn, the newest winning a tie —
becomes current, and an ordinary `styra` in a directory
whose Workspace has live work opens on that work with the navigator up, rather
than on the blank pending screen. A trailing prompt overrides this — that is
input the operator has already given, so it starts an Interaction of its own —
and so does any explicit CLI target (`--workspace`, `--view`, a subcommand),
which keeps its direct behavior.

Otherwise choosing a Workspace opens its Session picker; choosing a Session
attaches to its Interaction when live, otherwise it replays the stored
journal read-only. Neither step stops the Interaction the
client was previously viewing. An empty Workspace opens a blank pending Session
screen. `Esc`/`q` cancels without changing the current view.

Sending a message to a stopped, ended, or merely-viewed Session resumes it
automatically. It reopens the existing journal for append and starts a new
Interaction using the native provider id captured when the Session began. A
missing id or missing provider record is an error, without affecting
read-only journal replay; the typed message is preserved for a retry.

### Branching a Session

A Session can be branched: forked into a new sibling Session in the same
Workspace, seeded with its history up to some point or with only one selected
entry, optionally under a
different provider. Provider conversion is the special case where the
branch point is the end of the history and the provider changes; a
same-provider branch at an earlier point is a checkpoint or retry point.
Both go through the same server operation, `branch_session` (`x`/`B` below
are its two client-facing shortcuts), built on Genta's session conversion
(see genta/README.md) with one addition: `ConversionOptions::keep_messages`
truncates the parsed history to a prefix before re-serializing it, which is
what "branch at an earlier point" means at the transcript level.

A branch is always a fresh copy, never a live reference: the source Session,
its native transcript, and its Styra journal are left untouched, and nothing
either side does afterwards is visible on the other — the same way a git
branch's fork point does not move when the source gets new commits. The
branch always gets its own fresh native provider session id, even when the
provider does not change, since the provider's own `--resume` lookup searches
its whole session tree by id and could not otherwise tell the two apart. The
result records where it came from (`SessionOrigin`: the source Session id,
its provider, the cutoff, and whether the branch kept the prefix or only the
selected entry), which is not a live link — it is a historical fact, fixed at
branch time.

Both sides are marked. `branch_session` writes an `AgentEvent::Branched`
journal record into each: the branch's is its first line and names the source
(`branched from …`), the source's is appended at branch time and names the
branch (`branched to …`). A marker names the *other* Session's id, so it is a
link the operator can follow in either direction (`b` below). A live source
records its marker through its running interaction, so an attached client sees
it arrive in the event stream rather than only on the next replay; a source
that is merely stored gets the record appended to its journal. Markers are
copied like any other history when a branch is itself branched, but they are
never what `selected_only` resolves to — a boundary is not an entry the
operator could have selected. The event list does not show a branch's
inherited history at all: it begins at the last `branched from` marker, so the
first marker and everything copied after it stay hidden, and the operator
follows the marker to read them in the source. That marker stays locked at
the top of the pane while the branch's own work scrolls beneath it. A
`branched to` marker also shows, inside its band, the listed Sessions branched
off where it leads — each drawn as a marker of its own with its last message
beneath it, indented a step per generation — so a whole subtree reads from
the Session it started in. Each marker carries the `#tags` of the Session it
names after its name, as that Session's navigator row does. Finished branches are drawn too: the client asks
the server to keep every row descended from where its markers lead
(`keep_branches_of`), since it cannot name a finished branch it was never
sent.

The branch's Styra journal is seeded with the same chosen history as its native
provider transcript, so opening the new Session shows its starting context
immediately rather than an empty preview. Copied agent records retain the wire
protocol that produced them. This matters for provider conversion: historical
Claude lines still decode as Claude while new Codex app-server lines appended
after resume decode as Codex (and conversely).

Two client-facing shortcuts:

- `x` in the Session picker converts the selected Session's native transcript
  to Styra's other interactive provider, keeping the whole history. Carries
  over the source's name. The picker opens the new Session
  immediately on success, or shows the failure (most commonly a stored
  Session with no provider id, so nothing native exists to convert) without
  leaving the list.
- `B` in the event list opens a choice and branches the current Session under
  the *same* provider, seeded either with history through the selected entry or
  with only that entry. Confirming names the branch from its first message
  and starts it on that message in the background; the view stays on the
  source, which keeps running, and the branch joins the live list to be
  entered when the operator chooses — a branch takes a copy, so there is
  nothing to stop. The cutoff is resolved by timestamp — Styra's own journal and a
  provider's native transcript are decoded differently and do not otherwise
  line up — so a `RawLine`'s `at_ms` (via the selected entry's `raw_index`)
  is compared against each native message's own timestamp. An entry without a
  stable wire timestamp cannot be branched. The two clocks do not agree on the
  operator's own turns: the host sends a message before the provider stamps
  its copy of it, which would put the selected message just past a cutoff
  resolved from it. So when the cutoff lands on an operator message, the
  server names that message's text and keeps the native message matching it —
  branching through one's own turn must not branch through the previous one.
- `Enter` on a branch marker in the event list opens the Session that marker
  names, which is how an operator walks between a source and its branches.
  `b` remains a shortcut for that action. On any other entry, `Enter` keeps
  its normal fold/unfold behavior. The branches drawn beneath a `branched to`
  marker are rows of their own to `j`/`k`, which walk down through them
  before leaving the marker (and up onto the marker lands on its last one);
  `Enter` on one opens that branch. `↓`/`↑` step over them.

### Current Interactions

`a` opens the server's live Interactions as a navigator above the main event
list. There is no separate picker or conversation preview: moving with `j`/`k`
makes the highlighted Interaction current immediately by loading its complete
update history and durable input queue through the ordinary blocking client.
The Interaction previously shown keeps running on the server; only this
client's current view changes. No separate loader state shadows the current
screen. `Enter` merely closes the navigator.

The navigator refreshes its summaries while open. Interactions are listed
newest first by creation time, whatever they are doing, so a row does not move
when its activity changes. Each row shows the latest received agent message
on a subordinate line, updated along with those live summaries. All-Workspaces
mode always groups the rows beneath
Workspace headings; current-Workspace mode omits the one redundant heading.
`w` switches between those scopes. Launching in a directory that is a
Workspace's starts in current-Workspace mode. In All-Workspaces mode `ctrl-j`/`ctrl-k`
move by Workspace instead of by row, landing on the first Interaction under the
next or previous heading — with a long list of Workspaces that is one press per
Workspace rather than one per Interaction. `ctrl-k` from the middle of a group
stops at that group's own first Interaction before leaving it, so the jump is
symmetric with what `ctrl-j` skipped. In current-Workspace mode there is a
single group and the keys do nothing.
`a` or `Esc` closes the navigator. `D` removes a highlighted
stopped Interaction from the server. The next available Interaction becomes
current without closing the navigator; deleting the last one closes it and
returns Styra to its blank default state.

#### The overview

The navigator is a list, and a list is read one row at a time. `o` replaces
the main region with an **overview** instead: every Interaction whose agent
still takes turns — running, in the background, or idle — laid out as a grid
of tiles across every Workspace. It answers a different question from the
navigator: not "which one do I go to next" but "what is all of it doing right
now".

It reads the same snapshot the event loop already refreshes several times a
second for the footer's tally, so it costs no per-tile request. What a tile can
show is therefore what an `InteractionSummary` carries — the name, Workspace,
branch, selection, activity and its marks, and the clipped last agent message —
rather than a tail of each conversation, which would mean streaming every
Interaction's updates at once. The navigator's scope, completion and `/`
settings are deliberately not applied: a grid of the work in flight that hid
some of it, with nothing on screen to say so, would be worse than none. Stopped
and completed Interactions are not in flight and are left out. Running and
background work sorts before idle work, preserving Workspace order within
each group. `r` toggles a separate running-only filter, shown in the title,
which applies to both drawing and navigation. It still keeps what needs
attention — newly idle Interactions and the one on screen — so filtering
never hides work waiting on the operator.

The renderer chooses the number of columns from the terminal's width and
reports it back with the frame, which is how `j`/`k` know how far a column
step is. `Enter` makes the tile's Interaction current exactly as `n` does —
loaded outright, not cursored — and returns to its event list.

#### The list survives a restart

An Interaction leaves the server's list only when the operator removes it.
Everything else — a turn ending, an agent exiting, a plan window refusing the
work — leaves it there, stopped, because a stopped Interaction is still the
conversation the operator was having and still the row they go back to. A
restart used to be the one exception: the list lived in the server's memory
alone, so the next run came up empty and every open conversation had to be
found again among the stored Sessions.

So the list is mirrored into `roster.jsonl` in the store, beside the quota log,
and read back on the way up. It is rewritten whole and atomically whenever the
list changes and once more as the server goes down, so a graceful shutdown
records each row as it finally stood rather than as it stood when it opened.
The mirrored row is the summary itself rather than a key to rebuild one from:
most of a summary could be re-derived from the Session's stored metadata, but
the Driva policy could not — it is what that launch resolved against this host,
and re-deriving it would answer what a launch *now* would get while claiming to
describe the run that happened.

What comes back is the rows, not the agents. The processes died with the server
that owned them and nothing restarts them, so a restored row is `Stopped` with
the reason `server_restarted` — which is both what is true and what says that
resuming the Session is how an agent comes back. Loading one replays its
history out of the journal, the same reconstruction a resume seeds its stream
with, so the conversation reads; asking it for updates yields none, because
nothing is producing any. Removing it takes the row away for good. A row whose
Session directory has since been deleted is dropped on the way in rather than
listed as a conversation that cannot be opened. Deliberately *not* restored is
the unseen-idle notification, for the reason the quota log does not restore its
announcements: a notification is owed to the operator of the run that raised
it, and this is not that run.

### Starting sends nothing on its own

A bare `styra` invocation does not spawn the agent process by itself. It lands
in `Status::Pending` (`App::pending`): an `App`
with no session id yet, opened directly in input focus, and a `Live::Pending`
event-loop state that holds no session id or cursor. The operator's submitted
message is what triggers a `create_session`
request to the server — creating the journal, launching the sandboxed interaction
through Driva, and sending that first message once the agent is ready. A
launch failure (e.g. a missing binary) is reported by the server, logged in the
diagnostic view, and the typed message is restored to the box rather than lost,
so the operator can fix the problem and retry without retyping.

The one exception is a trailing CLI `PROMPT`: since that is already input the
operator gave (as a command-line argument, before the terminal even took
over), it launches immediately, exactly as it always has.

### Choosing what to launch

Because nothing is launched until the first message, the blank start screen is
also where *what to launch* is chosen. `L` (or `Ctrl+L`, since that screen opens
in input focus) opens a modal picker: one narrowing list of whole
`agent:model/effort` triples, and applying it records a `Selection` on the `App`; the status line updates with
it, so the screen always names what an `Enter` would
start. Nothing is launched or sent by picking: the operator's own message still
does that, as everywhere else.

Every row is a whole `Selection`: the agents' catalogs crossed with each
*model's* own effort ladder. That is why it is one list rather than three
columns — the constraint between the axes (a rung belongs to a model, not to an
agent) is discharged when the rows are built, so no reachable row names a
combination an agent would refuse and no move between columns has to retune
another. There is no row standing for "whatever the agent is configured for",
because no selection can express that. The list is typed at rather than stepped
through (`styra_ui::fuzzy_list`), which is what makes a list of every triple
navigable at all; the models the operator has confirmed before lead it.

The model catalog is a fixed list per agent, not a free-text field: for Claude
Code it is every id Anthropic lists as `Active` in its model-status table, as
full ids rather than the moving `opus`/`sonnet` aliases, so a journal records the
exact model a session ran on. A model outside that list can survive in stored
state, and the picker carries it as a row of its own so confirming cannot
silently swap it for a catalogued model; it can carry such an id, never author
one.

The picker is reachable in `Status::Pending`, and also while a Codex app-server
or Claude Code interaction is idle. Codex receives model and effort overrides
on the next `turn/start`. Claude receives an acknowledged `set_model` control
request before Styra releases the next user message; its effort remains fixed
because Claude's streaming control protocol exposes no corresponding setter.
Changing provider still requires a new Session. A running turn cannot be
changed in place.
Opening another Session (`Ctrl+V`) adopts that Session's recorded launch selection.

### Workspace, interaction, and sandbox details

The details view (`Ctrl+S`) shows the complete server snapshot of the Workspace,
the current Interaction's state, and answers "what can this agent touch":
isolation backend, command, working directory, network policy, and every mount. On a live
interaction that is a record, captured at spawn from the same `ExecutionRequest`
Driva executes. On the blank start screen there is nothing running to record,
but the policy is already decided — by the selection, the Workspace's standing
policy, and this launch's own inputs over it — so
the client asks the server for it with `plan_session` and shows that instead,
marked as planned. The server resolves it through the same profile, template and
mount resolution `create_session` uses, creating no session, journal or control
directory: the one thing a plan cannot name is the session id, so the broker
control mount carries a placeholder for the directory the launch will make.
Switching model before launch re-asks, since the profile a selection resolves to
carries its own mounts. The moment something launches, its own policy replaces
the plan.

### The sandbox is chosen where it is shown

While nothing has launched, the details view is also where the policy is decided.
Networking (`w`), the Driva templates to layer (`T`), and extra host mounts (`m`
to add, `x` to remove) are all editable there.

Those inputs are a [`LaunchPolicy`], and there are two of them — so the view
shows two panes with the same rows in the same order, and every editing key acts
on whichever pane `Tab` has focused. The focused pane is the bright one, carries
the mount cursor, and is named in the key hints under both; the other is muted.
That is the whole of the difference between changing what this conversation
needs and changing what the work always needs, which was previously the
difference between pressing a key and pressing a key followed by `W`.

Most of what a
given body of work needs from its sandbox is a property of the work, not of one
interaction with an agent about it: the corpus that has to be readable, the
toolchain template, whether anything here may reach the network. That belongs to
the Workspace, so a Workspace stores one — in `workspace.json` — and every
launch there starts from it, from any client. What is particular to
one interaction is the other: `App::launch`, seeded from the saved defaults with
this invocation's flags over it.

`LaunchPolicy::merge` is where the two become one, and it lives on the server
because the server is what resolves the result. It is additive by default: the
overlay's templates layer after the Workspace's (so a repeated name moves later,
where it wins), its mounts add to them (except one landing on a destination the
Workspace already binds, which replaces it rather than colliding with it), and a
stated `network` overrides an inherited one. Adding cannot express *dropping*
something the Workspace grants, so `ignore_workspace` (`I`) does: that launch
ignores the Workspace's policy entirely and carries its own.

The two layers are kept in two different places, so an edit to each is made
durable differently. This client owns the overlay while it is being edited: it
lives in memory until a launch or resume records it with the Session, which is
where every client opening that Session reads it back from, or until `D`
saves it as the client's standing default (only that half — saving the merge
would carry grants meant for one Workspace into launches everywhere else). The
server owns the Workspace's, and every launch path merges the *stored* one, so an
edit to that pane is sent the moment it is made rather than on request: a change
kept only in the client would be shown as part of the effective policy and then
quietly not applied. While such a send is outstanding or has failed, the pane
says `not stored` and `W` retries it; the planner also holds off, since a plan
made against the policy the server still has would not describe what is on
screen.

`U` is the bridge between the panes: it moves this interaction's settings up into
the Workspace's standing policy, storing the merge and emptying the overlay, so
what the next launch runs under does not change. It is for the setting that turns
out to belong to the work rather than to one conversation about it.

Every launch path — `create_session`, `plan_session`, `resume_session` — sends
the overlay and merges it against the Workspace on the server, which is what
makes the view editable at all: an edit is automatically re-planned (the plan is
keyed on the selection *and* the merged policy, so entering a Workspace with its
own grants re-asks too) and automatically applied when the operator's first
message finally starts the agent.

The client never resolves policy itself. It sends what the operator asked for —
template *names*, mount *requests* — and the server resolves both against the
Workspace's `driva.toml` and the host filesystem, so a bad path or an unknown
template is rejected at plan time, from the same code the launch would use. An
extra mount reaches Driva as an ordinary bind mount alongside the profile's own,
and the captured `DrivaOptions` therefore shows it without any special case. The
view still lists the effective set apart from both panes, because much of it is
in neither: the workspace, the profile's credential mounts and the broker's
control mount are not the operator's to drop from either layer. A grant that *is*
theirs is only ever in one pane, which is what says where to go to change it —
and `I`, which makes this interaction ignore the Workspace's policy entirely,
strikes that pane through rather than only reporting itself in a message.

Editing stops the moment an interaction exists. From then on the view is a
record of the sandbox an agent is confined to, and changing that means a new
session.

## Concurrency model

A live interaction runs entirely inside `styra-server`, on threads the interaction owns, each
forwarding over a channel to a per-interaction update collector:

- **Execution thread** — calls `driva::execute` and blocks for the interaction's
  lifetime; on return it sends the exit report.
- **Reader thread** — reads lines from the interaction's stdout pipe, records each
  verbatim to the journal, decodes it into a Styra event (or routes it through
  the app-server client), and forwards the result.
- **Stderr thread** — reads the agent's stderr, appends it to the diagnostics
  file, and streams each line to the log view as a diagnostic entry. Stderr is
  never interleaved into the event list.

The collector serializes these into a monotonically sequenced update history.
The `styra` TUI is a separate process and never touches the agent's pipes: it
owns terminal state and input, polls the update history over the socket with an
`after` cursor, and sends operator messages back over the socket for the server
to write to the interaction's stdin. Because updates are pulled by cursor rather than
pushed over a channel, a client can reconnect — or observe alongside other
clients — without coupling to the interaction's threads.

## Crate layout

The server-client split is also a crate split: two standalone crates, siblings
to `orka/` and `driva/`, linked by a plain path dependency (no workspace).

Three names describe distinct ownership:

- A **Workspace** is the durable top-level container and host-directory binding.
- A **Session** is one durable provider-native conversation, identity, and
  append-only journal within a Workspace.
- An **Interaction** is the optional live process, sandbox, pipes, protocol
  driver, shell, and update stream serving a Session.

Stopping an Interaction preserves its Session. Navigating to another Workspace
or Session only changes the client view. Native provider resume attaches a new
Interaction to an existing stopped Session.

```text
styra/server/            # the server application + its client interface library
  Cargo.toml             # package server: [lib] styra_server + [[bin]] styra-server
  src/
    lib.rs               # curated interface; server modules are pub for the binary
    main.rs              # server binary: a thin CLI shim over daemon::run
    daemon.rs            # server bootstrap: socket bind, store setup, serve loop
    spawn.rs             # connect-or-spawn: re-exec self as a detached daemon
    api.rs               # JSON wire types (interface)
    client.rs            # blocking Rust client over the socket (interface)
    types.rs             # data vocabulary that crosses the wire (interface)
    paths.rs             # default socket/store locations (interface + server)
    server.rs            # socket dispatch and the server-owned interaction manager
    server/
      automatic.rs       # automatic actions for interactions
      edit_report.rs     # each edited file described by errands, kept with the Session
      integration.rs     # integrating interaction changes
      native_transcripts.rs # provider-native conversation history
      provider_switch.rs # switching a Session's provider
      rebase.rs          # rebasing interaction changes
    interaction.rs               # one live agent interaction: Driva launch, pipes, threads
    journal.rs           # raw event/input capture and replay
    workspace.rs         # Workspace metadata and hierarchy
    git.rs               # host-side enclosing-repository discovery
    worktree.rs          # the linked checkout an interaction works in
    errand.rs            # one cheap, bounded, bare-sandbox question Styra asks for itself
    naming.rs            # an interaction's topic: what its branch and its Session are called

styra/tui/               # the terminal client application
  Cargo.toml             # package tui: [[bin]] styra; depends on server, styra-diff and styra-ui
  src/
    main.rs              # CLI entry and event-loop composition
    app.rs               # the App struct: what is left when each field below has a module
    timeline.rs          # the event list: rows, selection, filters, expansion
    ingest.rs            # how one AgentEvent changes that list and the status
    activity.rs          # the Interaction's status, background work, and progress
    raw.rs               # the wire lines and the place in them
    tail.rs              # a list read from its end: the log and the quota readings
    answer.rs            # the last turn's typed answer and the selection within it
    files.rs             # files the agent named, and where they are on this host
    references.rs        # the files one reply cites (`path:line`), and the choice among them
    config/              # the configuration trait — what opens a file, what opens a terminal — and the compiled-in defaults
    preview.rs           # the panel showing one entry in full, and how
    outbox.rs            # the pending contract and the queue of messages to send
    notices.rs           # short-lived notices, each on its own five-second clock
    help.rs              # the keyboard reference: whether it is open, and where in it
    interactions.rs      # the live Interactions navigator
    workspace.rs         # which Workspace is on screen and where it is on this host
    launch.rs            # the sandbox policy's two layers, and the keys that edit them
    mount.rs             # writing, reading and locating host mounts (pure)
    launcher.rs          # the agent/model/effort picker's state
    composer.rs          # the message buffer and prompt history
    edit_report.rs       # asking for the diff's edit report off the terminal thread
    presentation/        # App-to-presentation adapters and boundary tests; contains no widgets

styra/ui/                # package styra-ui, library styra_ui
  src/
    lib.rs               # Ui rendering operations, feedback, and terminal ownership
    application.rs       # whole-screen composition and overlay precedence
    event_list.rs        # event list and entry-log layout
    preview.rs           # side-panel and fullscreen preview rendering
    driva.rs             # launch-policy/details rendering
    picker.rs            # session/workspace/template picker rendering
    ...                  # shared chrome and the remaining focused renderers

styra/diff/              # package styra-diff: library styra_diff, [[bin]] styra-diff
  src/
    lib.rs               # the checkout diff view `d` opens, built on styra-ui
    state.rs             # what is compared, the diff read, and the view's actions
    keys.rs              # the view's keys, answered the same in Styra and on its own
    view.rs              # the header, file tree and patch, drawn as a styra-ui Panel
    files.rs             # a diff split into one patch per file (pure)
    report.rs            # a host-written description of each file's edits
    git.rs               # reading the diff, and the standalone program's base
    main.rs              # `styra-diff [-C DIR] [BASE]`: the same view on its own
```

Each of those owns one field of [`App`] and everything that is only about it,
so a feature is a module rather than a scattering of fields and methods over
the state struct. Where a decision needs both — a mount added to the Workspace's
layer has to reach the server, a selection move has to reset the preview scroll
— the module makes the decision and hands back what happened, and `App` (or the
event loop) does the part that is not its business to know about.

What earns a module is a rule, not a field count: the wire view's selection
tracking its tail, a preview offset that stops meaning anything when the
content changes, a contract belonging to the one question it was chosen for,
an Interaction switch carrying operator-owned state to the newly loaded screen.
Those rules were each re-established at several call sites over public fields
before they had a type to live in. What is left on `App` is the state that
belongs to no single module and the few methods that join two of them —
`toggle_raw` asks the timeline which wire line to enter on, `preview_entry`
asks it which entry the panel is pointed at.

The agent knowledge (`agent`), event decoding (`event`), app-server handshake
(`appserver`), and rendering (`render`) live in the `genta` library; the server
crate re-exports them, and the client crate reaches the event vocabulary,
`render`, and `agent::SandboxLayout` through the `server` crate's interface rather
than depending on `genta` or `driva` directly.

The `server` library deliberately exposes only what a client needs to
speak the API — `api`, `Client`, the `types` vocabulary, `paths`, and the
re-exported event/render surface. Its session-runner modules (`server`,
`interaction`, `journal`) are `pub` because the `styra-server` binary drives them,
but they are not part of the interface the client depends on. A headless client
example lives under `styra/server/examples/`.

Dependencies: the `server` crate depends on `driva` and `genta` (path),
`serde` / `serde_json`, `clap`, and `anyhow`; the `tui` crate depends on
`server` (path), `ratatui` with a `crossterm` backend, `clap`, and
`anyhow` — matching the suite's existing choices.

## Command-line surface

```text
styra [OPTIONS] [-- PROMPT]

  --socket <PATH>      styra-server socket (default: $XDG_RUNTIME_DIR/styra/styra.sock)
  --workspace <DIR>    Host directory mounted writable at its canonical path
  --network            Permit agent networking (providers may default this on)
  --view <SESSION>     Open a captured journal read-only instead of launching
  -d, --daemon         Start the background daemon and exit (no interface)
  --stop               Stop the daemon on the socket and exit

styra clean-worktrees [--all]

  --all                Every Workspace, not only the one covering the cwd
```

The `styra` TUI is a client of `styra-server`, but it need not be started
separately: `--socket` selects the server, and if none is listening there the
TUI spawns one as a detached daemon by re-exec'ing its own executable with a
serve sentinel in the environment (`styra_server::spawn`). Because `styra`
links the `styra_server` crate, that re-exec'd copy *is* the server — there is
no second binary to locate or install — and it outlives the client so live
interactions survive detach and quit.

The daemon runs until it is stopped or killed; it does not retire itself when
idle. `-d`/`--daemon` brings it up in the background without opening the
interface (idempotent — a no-op if one is already listening), and `--stop`
asks the daemon on the socket to remove the socket and exit, ending any live
interactions it owns with it. Both are pure lifecycle commands: they act and exit
without touching the terminal. An optional trailing `PROMPT` seeds the first turn so a
session can start with one message already sent, launching the interaction immediately;
without it, the application opens in input focus with an empty box and launches
nothing until the operator submits a message (see *Starting sends nothing on
its own*). `--view` opens the view/replay path over a stored
journal; it decodes with the session's own recorded profile and protocol.

## Relationship to Orka and the wishlist

Styra is the "Session runner" from `wishlist.wiki`: an interactive agent session
in JSON, each output a single-line expandable entry, stoppable without losing
the context, with the context being the raw JSON. It is intentionally the
interactive sibling of an Orka attempt — same isolation via Driva, same
raw-log-is-truth stance, same versioned decoder discipline — so that a session
Styra captures can later be promoted into an Orka/Linka node with little
friction. That promotion path is a future integration, owned by Orka, and is not
part of Styra's first form.

## Further reading

- [`../driva/DESIGN.md`](../driva/DESIGN.md) — the isolation interface Styra uses.
- [`../orka/DESIGN.md`](../orka/DESIGN.md) — the non-interactive counterpart and
  the origin of the aligned event vocabulary and decoder discipline.
- [`../wishlist.wiki`](../wishlist.wiki) — the "Session runner" and interactive
  Driva UI entries this design realizes.
