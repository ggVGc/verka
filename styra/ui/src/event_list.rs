//! The main event list: each entry a summary line that grows inline when
//! expanded, plus the empty-list start screen and the trailing status tail.

use crate::{
    chrome::PanelChrome,
    markdown::{EntryIndex, LinkDisplay},
    search::SearchView,
};
use std::time::Duration;
use styra_protocol::{
    event::{AgentEvent, Protocol},
    Contract, QueuedMessage,
};

/// Which row this is, and which state of it — see the host's event identity
/// (`tui::timeline::EventVersion`), which this mirrors.
///
/// A row is not identified by its position: the filters renumber those every
/// time they change. Nor by its event alone: a command completing or a task
/// reporting rewrites a row already on the list rather than appending a new
/// one. The pair is what stays true, and it is what [`entry_item`] keys its
/// cached rendering on.
///
/// Opaque here on purpose. This crate does not know how the host mints these
/// and only ever compares them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntryVersion {
    pub id: u64,
    pub revision: u32,
}

#[derive(Clone)]
pub struct EventEntry<'a> {
    pub event: &'a AgentEvent,
    /// Which row, and which state of it. See [`EntryVersion`].
    pub version: EntryVersion,
    pub expanded: bool,
    pub has_detail: bool,
    pub contract: Option<&'a Contract>,
    pub selected: bool,
    /// The Markdown link within this entry to mark, if link navigation is on it.
    pub link_highlight: Option<EntryIndex>,
    /// For an [`AgentEvent::Branched`] entry, what the host knows of the
    /// other session now. See [`BranchLink`].
    pub branch: BranchLink<'a>,
    /// Provider transition recorded by the linked branch's origin.
    pub branch_provider_switch: Option<(
        styra_protocol::agent::Provider,
        styra_protocol::agent::Provider,
    )>,
    /// The previous visible entry is another branch marker; share its lower border.
    pub branch_follows_marker: bool,
    /// On a selected marker, which of [`BranchLink::children`] — counted in
    /// the order they are drawn, each before its own — carries the cursor
    /// instead of the marker's own row.
    pub selected_branch: Option<usize>,
}

impl<'a> EventEntry<'a> {
    /// Create a collapsed, unselected row with no detail or branch metadata.
    pub fn new(event: &'a AgentEvent, version: EntryVersion) -> Self {
        Self {
            event,
            version,
            expanded: false,
            has_detail: false,
            contract: None,
            selected: false,
            link_highlight: None,
            branch: BranchLink::default(),
            branch_provider_switch: None,
            branch_follows_marker: false,
            selected_branch: None,
        }
    }
}

/// The session an [`AgentEvent::Branched`] marker leads to, as the host's
/// live roster has it now. Every field is `None` when the host has no row for
/// that id (it was never listed, or has since been forgotten), and for an
/// entry that is not a marker at all.
///
/// The event's own `name` field is not used for display: it is a snapshot
/// taken when the marker was written, and a rename afterward would leave it
/// stale. The same goes for the rest, which the event never carried.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchLink<'a> {
    /// The operator-facing name.
    pub name: Option<&'a str>,
    /// What it is doing, drawn as its row in the navigator draws it.
    pub state: Option<crate::interactions::InteractionState>,
    /// The agent's last message, already one line, as the navigator quotes
    /// it beneath the row.
    pub message: Option<&'a str>,
    /// The worktree it works in, named as the header names one, when that is
    /// not the worktree of the interaction the marker sits in. `None` when
    /// the two share one, and when either checkout is unknown.
    pub worktree: Option<&'a str>,
    /// The operator's `#tags` on it, as its navigator row lists them.
    pub tags: &'a [String],
    /// The sessions branched off this one in turn, each drawn beneath the
    /// marker as a marker of its own, indented a step per generation. Empty
    /// for a `branched from` marker: what was branched off its source is the
    /// interaction the marker sits in, and that one's siblings.
    pub children: Vec<BranchLink<'a>>,
}

pub enum EventListStatus {
    Pending,
    Running {
        elapsed: Duration,
        quiet: Option<Duration>,
        events: usize,
    },
    /// `reason` says what left the session idle, where saying it adds
    /// something: an interrupted turn and a finished one leave the same
    /// screen otherwise.
    Idle {
        reason: Option<String>,
        /// The turn that left it idle failed, so the line is drawn as an
        /// error rather than as the green of a turn that got done.
        failed: bool,
    },
    Background {
        elapsed: Duration,
    },
    Stopped {
        elapsed: Duration,
        reason: Option<String>,
        tone: crate::chrome::StopTone,
    },
    Ended,
}

/// Listed Interactions by activity, shown as a tight `running/idle/stopped`
/// tally: one glance at the fleet without opening the navigator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActivityCounts {
    pub running: usize,
    pub idle: usize,
    pub stopped: usize,
}

/// How the event list places its viewport around the selected entry. Each
/// way of moving the list picks one, replacing whatever came before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListAnchor {
    /// Keep the selected entry on screen with scrolloff. With the newest
    /// entry selected, the list follows it as it grows.
    #[default]
    Selection,
    /// Leave the viewport at the requested anchor while the selected entry's
    /// summary line is on screen, instead of re-applying scrolloff: moving
    /// between entries does not scroll.
    Kept,
    /// The selection just stepped up onto this entry from the one below. As
    /// [`Self::Kept`], but an entry too tall for the viewport shows its last
    /// rows rather than its first. Good for one frame: from then on, which of
    /// its rows show is up to scrolling.
    FromBelow,
    /// Place the selected entry in the middle of the viewport, so its
    /// immediate history remains readable above it.
    Centered,
    /// Explicit viewport scrolling: the view moves by the scroll delta,
    /// independently of the selection.
    Free,
}

pub struct EventListView<'a> {
    pub chrome: PanelChrome,
    pub entries: Vec<EventEntry<'a>>,
    /// The whole fleet's tally, on this pane's bottom border — see
    /// [`ActivityCounts`].
    pub activity: ActivityCounts,
    /// The list shows every event rather than the default conversation only,
    /// which the bottom border then says, along with `show_minor`.
    pub all_events: bool,
    /// Whether minor lifecycle events are among them; see [`all_events_title`].
    pub show_minor: bool,
    /// The interaction being shown has stopped working and left uncommitted
    /// changes in its repository — see [`crate::chrome::uncommitted_title`].
    pub uncommitted_changes: bool,
    /// The interaction's workspace is mounted read-only — see
    /// [`crate::chrome::read_only_title`].
    pub read_only: bool,
    pub usage: Option<(u64, u64, u64)>,
    pub can_configure_launch: bool,
    pub selection_name: String,
    pub requested_offset: usize,
    pub requested_row_offset: usize,
    /// Signed rendered-row movement to apply to the requested anchor.
    pub scroll_delta: i32,
    /// Where the selected entry was drawn last frame, if it is still the one
    /// selected. A pane that has changed width since — a preview opening
    /// beside it, say — re-wraps every entry, and the requested anchor would
    /// then push the selection down the screen; it stays on this row instead.
    pub rendered_selection_row: Option<SelectionRow>,
    /// Where the viewport sits relative to the selected entry.
    pub anchor: ListAnchor,
    /// Whether an explicit move toward older entries permits scrolloff to
    /// reveal rows above the current viewport anchor. Live content updates do
    /// not set this: a row changing height must not look like navigation.
    pub moved_backward: bool,
    pub protocol: Protocol,
    pub links: LinkDisplay,
    /// The `/` search: what has been typed, and whether the prompt still has
    /// the keys. See [`crate::search`].
    pub search: SearchView<'a>,
    pub status: EventListStatus,
    /// Messages written while the agent was busy, oldest first. They are
    /// listed under the status tail, where they will land once sent.
    pub queued: &'a [QueuedMessage],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventListFeedback {
    pub effective_offset: usize,
    pub effective_row_offset: usize,
    /// Where the selected entry was drawn, when it was in view.
    pub selection_row: Option<SelectionRow>,
    /// How much of the selected entry the viewport cut off, when any of it
    /// was in view.
    pub selection_overflow: Option<SelectionOverflow>,
}

/// Rendered rows of the selected entry beyond the top and the foot of the
/// viewport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionOverflow {
    pub above: usize,
    pub below: usize,
}

/// The screen row the selected entry's first line was drawn on, counted from
/// the top of the pane's inside, and the width its text was wrapped to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionRow {
    pub width: usize,
    pub row: usize,
}

pub struct EntryLogView<'a> {
    pub entries: Vec<EventEntry<'a>>,
    /// Whether this pane, rather than the event list above it, is holding the
    /// navigation keys. A focused pane wears the active border and names the
    /// key that hands them back; only then does any of its rows carry the
    /// selection, so the screen never shows two cursors at once.
    pub focused: bool,
    pub requested_scroll: u16,
    pub protocol: Protocol,
    pub links: LinkDisplay,
    /// The keys that move focus between the pane and the list, and that close
    /// it, as the client has them bound.
    pub focus_key: String,
    pub close_key: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntryLogFeedback {
    pub limit: u16,
    pub effective_scroll: u16,
}

/// Where an entry's header is displayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryContext {
    /// Includes summary text and an expansion marker for collapsed entries
    /// with detail. Expanded entries reserve the marker's space.
    EventList,
    /// The body already shows the full content, so the header omits summary
    /// text and expansion controls.
    Preview,
}

#[cfg(feature = "renderer")]
pub use rendering::*;

#[cfg(feature = "renderer")]
mod rendering;
