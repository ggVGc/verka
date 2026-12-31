# Styra client/server protocol

This directory is the source of truth for the protocol between the `styra`
client and `styra-server`.

## Transport

- The transport is a Unix domain socket.
- A connection carries exactly one request followed by exactly one response.
- Each message is UTF-8 JSON terminated by a newline.
- Requests are limited to 8 MiB.

`Request` is tagged by `operation` and carries variant fields under `data`.
`Response` is tagged by `type` and carries variant fields under `data`. Every
response is wrapped in `WireResponse`, tagged by `status` as either `ok` or
`error`.

For example:

```json
{"operation":"health"}
```

```json
{"status":"ok","response":{"type":"health","data":{"service":"styra"}}}
```

## Update cursors

The `updates` request supplies the last observed sequence in `after`. Its
response returns updates after that sequence and a `next` cursor. Passing that
`next` value as the following `after` value is safe. Multiple clients may hold
independent cursors.

Both `updates` and `stored_session` carry a `raw` flag, defaulting to `true`.
Setting it to `false` omits the verbatim agent wire lines: `updates` filters out
`raw` updates, and `stored_session` returns an empty `raw` list without
re-reading the journal to rebuild it. A client that renders only decoded events
should pass `false` — the wire lines dominate the size of a long interaction.

A resumed interaction seeds its update stream from stored history. The resume
response's `updates_after` cursor lets the resuming client skip history it has
already rendered; a newly attaching client starts from zero.

## Listing interactions

`list_interactions` takes an optional query. Without one, it lists every
interaction, including all the finished ones a previous server run left in the
roster, which on a long-lived server is most of them. Every query field narrows
the listing:

- `id`: only the interaction serving this Session
- `workspace_id`: only interactions in this Workspace
- `skip_done`: leave out Sessions that are completed, abandoned or sealed
- `skip_stopped`: leave out interactions whose agent takes no more messages
  (every restored row is one)
- `keep`: Session ids listed even when `skip_done` or `skip_stopped` would
  drop them, such as the one on a client's screen
- `keep_branches_of`: Session ids whose branches, and theirs in turn, are
  listed as if named in `keep`, such as the subtree a client draws beneath a
  branch marker

```json
{"operation":"list_interactions","data":{"skip_done":true,"keep":["styra-1"]}}
```

The server applies the query before it builds each summary, so rows left out
cost it nothing to read. A client that polls should ask only for what it
shows.

## Typed turn answers

A turn may name a `contract` — `text`, `lines`, `files`, or `json` — on its
`send_message` message, or on the seed `message` of a `create_session`. The
server frames that message with instructions describing the shape and the
`<styra:answer>` … `</styra:answer>` delimiters the reply must sit in, and
records the contract with the session. Framing is server-side so every client
asks for a shape in the same words; a client that framed its own message would
be sending an answer the parser has never been taught to read.

Because the framing is appended server-side, the message a client sees echoed
back in the event stream is the framed one. `contract::unframe` is the exact
inverse of the framing and recovers the operator's own text and the contract
from it, so a client can show what they wrote rather than the boilerplate; the
verbatim line is still in the journal and the raw stream either way.

The answer is fetched separately, not returned by `send_message`: a turn takes
minutes, and a connection carries one request. The client polls `updates` as it
would for any turn, and after `turn.completed` issues `turn_answer`:

```json
{"operation":"turn_answer","data":{"id":"styra-1"}}
```

```json
{"status":"ok","response":{"type":"answer","data":{
  "contract":"files",
  "value":{"contract":"files","value":[{"path":"src/auth.rs","line":12}]},
  "source":"…the agent message it was parsed from…"}}}
```

`turn_answer` parses the session's most recent agent message, so it answers a
live interaction and a stored session alike. Its optional `contract` field
overrides the recorded one, which is how an answer is re-read as another shape
and how a turn sent untyped is typed after the fact. Without it, a session that
has never had a typed turn is an error rather than a guess.

The value is tagged by the contract that produced it, so a client dispatches on
the answer alone. `line` and `column` in a `files` answer are 1-based and absent
when the agent named none — the difference between naming a file and naming a
position in it.

A reply that did not satisfy its contract is an answer too, not an error in
place of one: `value` is absent, `error` says what was wrong, and `source`
still carries what the agent said.

```json
{"status":"ok","response":{"type":"answer","data":{
  "contract":"json",
  "error":"the answer block is not valid JSON",
  "source":"I had trouble with that one."}}}
```

Only the absence of any reply to read — a session that has not answered yet, or
was never sent a typed turn — is a protocol error, since there is nothing to
return. An agent that answered well but framed it badly has produced something
worth showing, and a client handed only the complaint could not show it.

A contract also survives the durable input queue: `queue_message` takes the same
`SendMessage` as `send_message`, and `queued_messages` and `take_queued_message`
return `{"text":…,"contract":…}` objects rather than bare strings. A queue file
written before contracts existed is an array of strings and still loads, as
untyped messages.

## The message box

`session_composer` and `set_session_composer` read and replace what the
operator has in a Session's message box: the boxes a message is being built
from, which one they were typing in, and the messages already sent from it.
The server stores it beside the Session's journal as `composer.json` and keeps
the newest 200 history entries; it does not otherwise interpret it. A Session
nobody has typed in answers with an empty box. Writes replace the whole state,
so two clients typing into the same Session at once overwrite each other.

## Audio transcription

`transcribe_audio` takes a host file path and nothing else. The server
transcribes it in its own process with a local Whisper model, so no agent
provider, Session, or sandbox is involved and no interactive quota is spent.
The model is loaded once per server and kept. It is never downloaded on
demand: the weights are fetched separately by
`styra-transcribe --download-model`, and a request made before that fails
naming the command to run.

Transcription is compiled in only by the `audio` Cargo feature, which is off
by default. A server built without it still knows the request, and answers it
with an error saying how to rebuild.

The client also reports recording start, stop, and client-side capture
failures so the server can print the whole lifecycle. A manually run server
prints those lines to its terminal; the automatically spawned daemon redirects
the same stdout to `styra-server.log`. Successful completion includes the full
transcript.

```json
{"operation":"transcribe_audio","data":{"path":"/tmp/note.wav"}}
```

```json
{"status":"ok","response":{"type":"audio_transcript","data":"Meeting at ten."}}
```

## Clients in other languages

The Serde definitions are also the source client libraries in other languages
are generated from: `../codegen` parses this directory's type definitions (and
the Genta and Driva vocabularies they embed) into a model of the wire surface,
and a backend per language writes it out — the operations, the field names, the
enum spellings, and a validator driven by them.

Two languages are generated today:

| | | |
|---|---|---|
| Lua | `../../lua/styra/protocol.lua` | `../../lua/README.md` |
| Elixir | `../../elixir/lib/styra/protocol.ex` | `../../elixir/README.md` |

Both are written into this crate's own directory rather than into the client
beside them, so that the protocol has exactly one home — a second copy is the
drift the generator exists to prevent, whether or not a test would catch it.
What the clients contribute is a socket and a codec, and each reaches the
vocabulary the way its language reaches anything: `styra-elixir` declares a
path dependency on `elixir/`, and `svara`, having no manifest to declare
anything in, puts `lua/` on its search path.

Reading the protocol and writing a module are separate halves, so a third
language is a backend rather than a second generator. What a backend decides is
its own language's business — how an identifier is spelled, whether an absent
value and a null are the same thing, whether a refusal is raised or returned —
and the two that exist disagree about all three.

Nothing about the protocol is duplicated by hand there, and a test fails if the
checked-in file stops matching the definitions. A change made here that the
generator cannot describe is therefore a failing build rather than a client
that quietly drifted out of step.

## Compatibility

The Serde definitions in this directory are the structural wire contract.
Operation names, response type names, field names, enum spellings, and framing
must not be changed accidentally. Serialization-shape tests live beside the
definitions.

The protocol currently has no explicit version field. Incompatible changes
therefore require coordinated client and server updates.

`Request` uses `deny_unknown_fields`, so a new client's request against an older
server is refused rather than silently misread. New fields are therefore added
as optional, with an absent value meaning what the protocol meant before it
existed: no `contract` is an ordinary untyped turn, exactly as every turn was.


`interaction_actions` takes a Session `id` and returns its durable action
lifecycle records, oldest first. It works for live and stored Sessions. A
record carries the original request (or an automatic commit), timestamp,
affected Session ids, origin, and status. Match the record `id` to join
`started` with `succeeded` or `failed`; a missing terminal record means the
outcome is unknown. Reading action history does not append another action.

`interaction_processes` takes a Session `id` and returns the processes running
in its sandbox at that moment: everything in the sandbox's PID namespace,
including processes that daemonized away from the agent. Each carries its host
`pid`, its `sandbox_pid` inside the namespace (the sandbox's init is 1), its
host `parent_pid`, the kernel `state` letter, `command`, `threads`, and
`rss_kib`. The answer is `null` when no sandbox runs for the Session — it is
stopped, or still starting. It is a snapshot; a client showing it polls.

### Retargeting an interaction

`retarget_session` takes `id` and `target` (an existing local branch). It saves
a copy of the interaction's branch under a new name, then rebases the
interaction's own commits onto the new target. The interaction keeps its branch
name. It returns `rebase_started`; poll `session_rebase_status` for progress
and the result, as with `rebase_session`. Conflict resolution uses the same model
as a normal rebase. Retry a stopped rebase with `rebase_session`.

`session_branch_history` takes `id` and returns `session_branch_history` containing
saved copies of the interaction's branch, oldest first. Each entry has `branch` and `branched_from` (the
original target branch and base commit). Branch refs remain in Git. History is
stored with the session and survives server restarts and worktree cleanup.

`restore_session_branch` takes `id` and `branch` from that history and returns
`accepted` after moving the interaction's branch back to that copy's commit
without rebasing; the branch name does not change. It restores the saved
target/base, saves a copy of the commit being left in history, and drops the
restored copy from history (its Git ref is kept). Retargeting and
restoring require an idle interaction, committed changes, no queued messages,
and a checkout that is not shared by another active interaction. Finish an
ongoing rebase before changing branches. Sealed sessions cannot change branches.

## Base branch of a new worktree

`create_session` with `create_worktree: true` accepts an optional
`base_branch`: a local branch name the new branch and linked worktree start
from, in place of the `checkout_from` Session's branch or the Workspace HEAD.
It becomes the new checkout's integration target. A name that is not a local
branch is rejected, as is `base_branch` without `create_worktree`. The TUI
offers it as a fuzzy picker (`Alt+B` on the blank screen) listing local
branches newest commit first.

## Checkout comparison branches

In an interaction’s diff view, `b` opens a fuzzy branch picker. Local branches
are ordered by their tip commit’s committer date, newest first; filtering
preserves that order. “Automatic” restores the integration target or first
snapshot baseline.

`diff_branches` takes `{id}` and returns a `diff_branches` response containing
branch names in that order. `set_diff_branch` takes `{id, branch}`, where
`branch` is a local branch name or `null` for automatic, and returns
`accepted`. The selection is saved with the session and survives reopening
or resuming its interaction. It changes the diff comparison only.

`diff_base` resolves the selected branch’s merge base with the checkout’s
HEAD. An invalid, missing, or unrelated branch is rejected before saving.

### Branch checkout choice

`branch_session` accepts an optional `checkout`: `share_source` copies the
chosen conversation history while reusing the source directory and Git branch,
including uncommitted changes; `new_worktree` creates a separate branch and
linked worktree at the source branch tip (or Workspace HEAD when the source
has no managed checkout). It requires a Git repository. Omitting `checkout`
preserves existing behavior: fork a managed source checkout, otherwise share
the Workspace directory. The history cutoff never rewinds files. Each sibling
records its checkout independently and retains its own native transcript and
conversation origin. A cleaned source checkout is restored when shared again.
