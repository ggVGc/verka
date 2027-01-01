//! The semantic roles the Styra UI colors by.
//!
//! Every entry here names a role, not a color: renderers select from this
//! module so the interface can be recolored in one place by editing
//! [`crate::palette`] instead. Where several roles share a hue, they point at
//! the same palette constant rather than repeating its value.

use crate::palette;
use ratatui::style::Color;

/// Outgoing branch links point to a child session; incoming links name its source.
pub const BRANCH_TO: Color = palette::SOFT_CYAN;
pub const BRANCH_FROM: Color = palette::PEACH;

/// `Normal`.
pub const TEXT: Color = palette::WHITE;
/// `Visual` / `TabLine` text.
pub const MUTED_TEXT: Color = palette::LIGHT_GRAY;

/// Low-emphasis supporting information, such as ids, origins, queued text,
/// and explanatory suffixes.
pub const ADDITIONAL_INFO: Color = palette::TAN;

/// `Type`.
pub const ACCENT: Color = palette::OLIVE;
pub const LIGHT_ACCENT: Color = palette::DUSTY_ROSE;
/// `Function`.
pub const INFO: Color = palette::PALE_PINK;
pub const SUCCESS: Color = palette::TERMINAL_GREEN;
pub const WARNING: Color = palette::TERMINAL_YELLOW;
/// The running status in a pane's top border, in the hue of the log's own
/// `working …` line.
pub const RUNNING_STATUS: Color = RUNNING;
/// A quota nearing its limit, on the quota screen and in the footer.
pub const QUOTA_WARNING: Color = palette::TERMINAL_YELLOW;
/// A workspace heading in the live-interactions navigator.
pub const WORKSPACE_NAME: Color = palette::GOLD;
/// Top-level interaction names stand slightly above their nested branches.
pub const TOP_LEVEL_INTERACTION_NAME: Color = palette::WHITE;
pub const NESTED_INTERACTION_NAME: Color = palette::WHITE;
/// The hue the top of the cursor's branch line has its name tinted toward.
pub const BRANCH_ROOT_NAME_TINT: Color = palette::RED_FG;
/// A worktree named in a navigator row's branch column: a cool hue, so it
/// stands apart from the warm workspace headings and branch names around it.
pub const DIRECTORY_NAME: Color = palette::SOFT_CYAN;
/// An interaction's `#tags`: apart from the status flags that share their
/// row.
pub const INTERACTION_TAG: Color = palette::PEACH;
/// The `↳` and `↱N` fork icons at either end of a branch the cursor's
/// interaction is part of, lifted out of their usual muted text.
pub const BRANCH_LINK: Color = LIGHT_ACCENT;
/// Work left uncommitted: the `!` ahead of such an interaction and the
/// notice on its pane's border.
pub const UNCOMMITTED: Color = palette::AMBER_YELLOW;
/// The spinner of a running turn, in the navigator and the log: the loudest
/// hue on its row, a step brighter than the yellow that means work left
/// uncommitted.
pub const RUNNING: Color = palette::BRIGHT_AMBER;
/// An idle overview tile's frame: a soft green, so idle reads as idle, yet
/// apart from the terminal green that calls attention to an interaction that
/// has just become idle.
pub const OVERVIEW_IDLE_FRAME: Color = palette::GREEN;
/// The overview's frame while it shows a single Workspace, in the hue of the
/// Workspace headings, so the narrowed grid is not mistaken for the whole
/// fleet.
pub const OVERVIEW_WORKSPACE_FRAME: Color = WORKSPACE_NAME;
pub const OVERVIEW_NEWLY_IDLE_FRAME: Color = SUCCESS;
pub const ERROR: Color = palette::TERMINAL_RED;
/// `Special`.
pub const SPECIAL: Color = palette::PINK;
/// The warning hue a step down.
pub const MUTED_WARNING: Color = WARNING;
/// `SignColumn`.
pub const CODE_BACKGROUND: Color = palette::NEAR_BLACK;
/// Inline Markdown code that is neither a link nor a file reference, on the
/// terminal's own black, so a quoted term reads apart from the yellow of the
/// code that can be followed.
pub const INLINE_CODE: Color = palette::PEACH;
pub const INLINE_CODE_BACKGROUND: Color = palette::TERMINAL_BLACK;
/// Inline code that is also a link or a file reference, on orgone's
/// `DiffChange` red.
pub const ENTRY_CODE: Color = palette::TERMINAL_YELLOW;
pub const ENTRY_CODE_BACKGROUND: Color = palette::DARK_WINE;

/// Truly inactive controls and chrome retain a subdued, low-key color.
pub const INACTIVE: Color = palette::STONE;
pub const MODAL_BACKDROP: Color = palette::STONE;

/// Reason text appended to a row in the live-interactions navigator.
///
/// Kept separate from inactive chrome so this status information can be
/// recolored without changing disabled controls, borders, or markers.
pub const INTERACTION_STATUS_INFO: Color = palette::STONE;

/// Why a stopped interaction stopped, one hue per reason, so the way it ended
/// reads at a glance in the status title, the navigator row and the log tail.
/// The operator paused it: the tan of supporting information, calm and
/// deliberate.
pub const STOP_PAUSED: Color = ADDITIONAL_INFO;
/// The operator finished with it.
pub const STOP_COMPLETED: Color = palette::GREEN;
/// The operator gave up on it.
pub const STOP_ABANDONED: Color = palette::SLATE;
/// Finished for good.
pub const STOP_SEALED: Color = palette::DEEP_GREEN;
/// Integration landed its work and cleaned up after it.
pub const STOP_INTEGRATED: Color = palette::SEA_GREEN;
/// Integration landed its work, but not the cleanup after it.
pub const STOP_INTEGRATION_PENDING: Color = palette::GOLD;
/// A plan window refused the work.
pub const STOP_RATE_LIMITED: Color = palette::AMBER_ORANGE;
/// The last turn failed.
pub const STOP_FAILED: Color = ERROR;
/// The agent's process went away on its own.
pub const STOP_EXITED: Color = SPECIAL;
/// The server run that owned it went down.
pub const STOP_SERVER_RESTARTED: Color = palette::MAUVE;
/// The server run that owned it went down partway through a turn.
pub const STOP_SERVER_RESTARTED_MID_TURN: Color = palette::ROSE;
/// Stopped without saying why.
pub const STOP_UNKNOWN: Color = INACTIVE;

/// Behind top-level interactions in the navigator, barely off the
/// terminal's own background used for nested branches.
pub const ALTERNATE_ROW_BACKGROUND: Color = palette::FAINT_GRAY;
/// Behind the navigator's cursor row: a faint warm orange, a step above
/// [`ALTERNATE_ROW_BACKGROUND`].
pub const SELECTED_ROW_BACKGROUND: Color = palette::FAINT_ORANGE;
/// Behind a navigator row for a moment after something new happens on it:
/// bright enough over either of the backgrounds above to catch the eye.
pub const FLASHED_ROW_BACKGROUND: Color = palette::RULE_GRAY;
/// The name on the navigator's cursor row, whatever its status, and the text
/// of the event list's selected entry: apart from the colors around them.
pub const SELECTED_LIVE_INTERACTION_TEXT: Color = palette::BRIGHT_YELLOW;
pub const SELECTED_INTERACTION_TEXT: Color = palette::YELLOW_WHITE;
/// The name of the file selected in a diff's file tree: white with a slight
/// pink tint, set apart from the other names without shouting.
pub const SELECTED_FILE_NAME: Color = palette::PALE_PINK;
/// Behind the commit selected in a diff's commit list: a soft red, so the
/// commit whose patch is shown stands out whether or not the list has the keys.
pub const SELECTED_COMMIT_BACKGROUND: Color = palette::EMPHASIS_RED;
/// The bar drawn over the navigator's and the event list's left border beside
/// the cursor's row: the cursor's own text color, so the two read as one mark.
pub const SELECTED_ROW_EDGE: Color = SELECTED_LIVE_INTERACTION_TEXT;
/// The block behind the status marker at the head of a navigator row, a
/// subdued tint of the marker's own hue.
///
/// Waiting to start: [`INFO`].
pub const PENDING_STATUS_BACKGROUND: Color = palette::PALE_PINK_TINT;
/// Working: [`RUNNING`].
pub const RUNNING_STATUS_BACKGROUND: Color = palette::AMBER_TINT;
/// Idle: [`SUCCESS`].
pub const IDLE_STATUS_BACKGROUND: Color = palette::GREEN_TINT;
/// Working in the background: [`MUTED_WARNING`].
pub const BACKGROUND_STATUS_BACKGROUND: Color = palette::MUTED_ROSE_TINT;
/// Stopped: [`INACTIVE`], the same block whichever stop's hue the marker is in.
pub const STOPPED_STATUS_BACKGROUND: Color = palette::STONE_TINT;
/// Failed: [`ERROR`].
pub const ERROR_STATUS_BACKGROUND: Color = palette::RED_TINT;
/// Ended: [`INACTIVE`].
pub const ENDED_STATUS_BACKGROUND: Color = palette::STONE_TINT;
/// The same blocks lit up on the navigator's cursor row, which is marked by
/// nothing else.
pub const PENDING_STATUS_HIGHLIGHT: Color = palette::PALE_PINK_TINT_BRIGHT;
pub const RUNNING_STATUS_HIGHLIGHT: Color = palette::AMBER_TINT_BRIGHT;
pub const IDLE_STATUS_HIGHLIGHT: Color = palette::GREEN_TINT_BRIGHT;
pub const BACKGROUND_STATUS_HIGHLIGHT: Color = palette::MUTED_ROSE_TINT_BRIGHT;
pub const STOPPED_STATUS_HIGHLIGHT: Color = palette::STONE_TINT_BRIGHT;
pub const ERROR_STATUS_HIGHLIGHT: Color = palette::RED_TINT_BRIGHT;
pub const ENDED_STATUS_HIGHLIGHT: Color = palette::STONE_TINT_BRIGHT;

/// A restrained cue behind operator-authored rows, separating prompts from
/// agent output without turning the log into chat bubbles. Paired with
/// [`USER_TEXT`].
pub const USER_MESSAGE_BACKGROUND: Color = palette::DARK_GREEN_TINT;
/// Host-authored branch, provider, and model/effort changes in the log. Branch
/// markers are drawn in [`BRANCH_TO`] and [`BRANCH_FROM`] instead.
pub const CONVERSATION_CHANGE: Color = palette::MAUVE;
pub const CONVERSATION_CHANGE_BACKGROUND: Color = palette::DARK_MAUVE_TINT;
/// Surviving edits from the selected turn in the full diff.
pub const DIFF_TURN_BACKGROUND: Color = Color::Rgb(62, 58, 30);
/// Behind a diff's added and removed lines, as Neovim's diff mode draws them:
/// `DiffAdd` and `DiffChange`. Dark enough that the code's own colors, which
/// both keep, still read over them.
pub const DIFF_ADDED_BACKGROUND: Color = palette::DARK_TEAL;
pub const DIFF_REMOVED_BACKGROUND: Color = palette::DARK_BRICK;
/// Edited words, on added and removed lines alike: `DiffText`, which replaces
/// the words' syntax colors.
pub const DIFF_WORD_BACKGROUND: Color = palette::PETROL;
pub const DIFF_WORD_FOREGROUND: Color = palette::MINT;
/// Behind one side of a side-by-side diff where only the other has a line:
/// a neutral gray, so it reads as neither an addition nor a removal.
pub const DIFF_MISSING_BACKGROUND: Color = palette::FAINT_GRAY;
/// The `+` and `-` of changed lines, and the line numbers that stand in for
/// them: `GitGutterAdd` and `GitGutterDelete`.
pub const DIFF_ADDED_SIGN: Color = palette::SIGN_GREEN;
pub const DIFF_REMOVED_SIGN: Color = palette::SIGN_RED;
/// Replacement line numbers in the whole-file preview: `GitGutterChange`.
pub const DIFF_MODIFIED_LINE_NUMBER: Color = palette::SIGN_YELLOW;
/// Stronger, soft fills for the diff overview's contiguous edit sections.
pub const DIFF_MAP_ADDED: Color = palette::GREEN_TINT_BRIGHT;
pub const DIFF_MAP_REMOVED: Color = palette::RED_TINT_BRIGHT;
/// Subdued additions and removals in the file list's count columns.
pub const DIFF_COUNT_ADDED: Color = palette::DEEP_GREEN;
pub const DIFF_COUNT_REMOVED: Color = palette::MUTED_ROSE;
/// The dashed cut between a diff's hunks: a cool hue the warm syntax colors
/// never use, so the gap reads apart from the code around it.
pub const DIFF_HUNK_CUT: Color = palette::SOFT_CYAN;
/// Behind a diff's file headers, so each file's patch opens under a bar.
pub const DIFF_FILE_HEADER_BACKGROUND: Color = palette::DARK_GRAY;
/// The rules either side of a diff's file headers: the header bar's grey, a
/// little brighter, so they read as the bar's edges.
pub const DIFF_FILE_RULE: Color = palette::RULE_GRAY;
/// The faint rule a Workspace heading runs out to the edge of the
/// interactions pane, so each workspace's rows read as their own group.
pub const WORKSPACE_RULE: Color = palette::RULE_GRAY;
/// `CursorLine`.
pub const SELECTION_BACKGROUND: Color = palette::DARK_GRAY;
/// What faded text fades toward: the code background, so it recedes into
/// the pane rather than turning grey.
pub const INHERITED_FADE_TOWARD: Color = palette::NEAR_BLACK;
/// Text on a continuation line. It is subdued without looking disabled.
pub const SUBORDINATE_TEXT: Color = MUTED_TEXT;
/// `PreProc` / `MatchParen` text.
pub const SELECTION_MARKER: Color = palette::BRIGHT_YELLOW;
/// The glyph at the head of the interaction log's selected entry: red rather
/// than [`SELECTION_MARKER`], so the cursor is easy to find down the log.
pub const SELECTED_ENTRY_MARKER: Color = palette::BRIGHT_YELLOW;
/// The focused Markdown link: visible without the hard yellow used for a row
/// cursor, since it sits directly behind the link's own syntax styling.
pub const LINK_HIGHLIGHT_BACKGROUND: Color = palette::MUTED_WINE;
/// Markdown link labels: the rose of [`LIGHT_ACCENT`], so a link reads as a
/// link rather than as the near-white of [`INFO`].
pub const MARKDOWN_LINK: Color = LIGHT_ACCENT;
/// Markdown headings: the gold of a navigator group heading, so a section
/// in a reply reads like a section anywhere else in the UI.
pub const MARKDOWN_HEADING: Color = WORKSPACE_NAME;
/// Markdown block quotes: the tan of supporting information, in place of
/// the terminal's own green, which belongs to success and the operator.
pub const MARKDOWN_QUOTE: Color = ADDITIONAL_INFO;
pub const LIVE_MARKER: Color = SUCCESS;

pub const AGENT_TAG: Color = palette::TAN;
pub const USER_TAG: Color = palette::MEDIUM_GREEN;
/// `Directory`.
pub const SHELL_TAG: Color = palette::ORANGE;
pub const AGENT_TEXT: Color = TEXT;
/// On [`USER_MESSAGE_BACKGROUND`].
pub const USER_TEXT: Color = palette::PALE_GREEN;

/// `Identifier`.
pub const JSON_KEY: Color = palette::PALE_YELLOW;
pub const JSON_STRING: Color = palette::PEACH;
pub const JSON_NUMBER: Color = palette::PEACH;
pub const JSON_LITERAL: Color = SPECIAL;
pub const JSON_PUNCTUATION: Color = INACTIVE;

/// `tui-markdown` delegates fenced-code highlighting to a TextMate theme, so
/// its syntax colors live here too. TextMate requires literal RGB hex values;
/// keeping the theme beside the other entries preserves one configuration
/// point for the entire UI. The scopes mirror orgone's syntax groups and the
/// hex values match the [`crate::palette`] entries of the same hue.
pub const MARKDOWN_CODE_KEYWORD: Color = palette::TAN;
pub const MARKDOWN_CODE_THEME: &str = r##"
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>name</key><string>Styra</string>
  <key>settings</key>
  <array>
    <dict><key>settings</key><dict>
      <key>background</key><string>#121212</string>
      <key>foreground</key><string>#FFFFFF</string>
    </dict></dict>
    <dict><key>scope</key><string>comment</string><key>settings</key><dict>
      <key>foreground</key><string>#A8A8A8</string>
    </dict></dict>
    <dict><key>scope</key><string>string</string><key>settings</key><dict>
      <key>foreground</key><string>#FFD7AF</string>
    </dict></dict>
    <dict><key>scope</key><string>constant, constant.numeric</string><key>settings</key><dict>
      <key>foreground</key><string>#FFD7AF</string>
    </dict></dict>
    <dict><key>scope</key><string>keyword, storage</string><key>settings</key><dict>
      <key>foreground</key><string>#D7AF87</string>
    </dict></dict>
    <dict><key>scope</key><string>keyword.operator, constant.character.escape</string><key>settings</key><dict>
      <key>foreground</key><string>#FF87AF</string>
    </dict></dict>
    <dict><key>scope</key><string>meta.preprocessor, keyword.control.import</string><key>settings</key><dict>
      <key>foreground</key><string>#FFFF87</string>
    </dict></dict>
    <dict><key>scope</key><string>entity.name.function</string><key>settings</key><dict>
      <key>foreground</key><string>#FFD7D7</string>
    </dict></dict>
    <dict><key>scope</key><string>support.function, meta.function-call</string><key>settings</key><dict>
      <key>foreground</key><string>#D7B2BC</string>
    </dict></dict>
    <dict><key>scope</key><string>entity.name.type, storage.type, support.type</string><key>settings</key><dict>
      <key>foreground</key><string>#D7D787</string>
    </dict></dict>
    <dict><key>scope</key><string>variable, entity.name.tag</string><key>settings</key><dict>
      <key>foreground</key><string>#FFFFD7</string>
    </dict></dict>
    <dict><key>scope</key><string>invalid</string><key>settings</key><dict>
      <key>foreground</key><string>#AA0000</string>
    </dict></dict>
  </array>
</dict>
</plist>
"##;

pub const RESET: Color = palette::RESET;
