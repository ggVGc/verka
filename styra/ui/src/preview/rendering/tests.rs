use super::*;

fn roots() -> Vec<String> {
    vec!["/tmp/styra/workspace".into(), "/home/op/project/".into()]
}

#[test]
fn unicode_preview_scroll_counts_each_wrapped_row_once() {
    let lines = wrap_preview_lines(
        vec![Line::from("界界界界界界界"), Line::from("e\u{301}👩‍💻界")],
        6,
        2,
        0,
    );
    assert!(lines.iter().all(|line| line.width() <= 6));
    assert_eq!(lines.len(), 4);
    assert_eq!(preview_scroll_limit(&lines, 6, 2), 2);
}

#[test]
fn a_path_under_the_workspace_starts_with_a_muted_shorthand() {
    for path in [
        "/tmp/styra/workspace/src/retry.rs",
        "/home/op/project/src/retry.rs",
    ] {
        let line = changed_path_line(path, &roots());
        let texts: Vec<&str> = line
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        assert_eq!(texts, [WORKSPACE_SHORTHAND, "src/retry.rs"]);
        assert_eq!(line.spans[0].style.fg, Some(theme::MUTED_TEXT));
        assert_eq!(line.spans[1].style.fg, Some(message_text_color("files")));
    }
}

/// A sibling that only shares the root's leading characters is not in it,
/// and a path elsewhere is shown whole.
#[test]
fn a_path_outside_the_workspace_is_shown_whole() {
    for path in ["/tmp/styra/workspace2/a.rs", "/etc/hosts", "src/a.rs"] {
        let line = changed_path_line(path, &roots());
        assert_eq!(line.spans.len(), 1, "{path}");
        assert_eq!(line.spans[0].content, path.to_owned());
    }
}

fn view_of(event: &AgentEvent) -> PreviewView<'_> {
    PreviewView {
        entry: Some(EventEntry {
            event,
            version: crate::event_list::EntryVersion { id: 0, revision: 0 },
            expanded: false,
            has_detail: true,
            contract: None,
            selected: false,
            link_highlight: None,
            branch: Default::default(),
            branch_provider_switch: None,
            branch_follows_marker: false,
            selected_branch: None,
        }),
        entry_change: None,
        workspace_roots: roots(),
        protocol: Protocol::default(),
        target: PreviewTarget::Selection,
        links: LinkDisplay::Compact,
        branch_log: None,
        file_target: None,
        answer_target: None,
        requested_scroll: 0,
        fullscreen: false,
    }
}

fn texts(lines: &[Line<'_>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

#[test]
fn a_command_preview_shows_the_command_and_its_output_a_blank_line_apart() {
    let event = AgentEvent::CommandCompleted {
        command: "cargo test --workspace".into(),
        status: "completed".into(),
        exit_code: Some(0),
        output: "24 passed\nall done".into(),
    };
    let texts = texts(&preview_lines(&view_of(&event), 80));
    let command = texts
        .iter()
        .skip(1)
        .position(|text| text.contains("cargo test --workspace"))
        .map(|row| row + 1)
        .expect("the command below the summary");
    let output = texts
        .iter()
        .position(|text| text.contains("24 passed"))
        .expect("the output");
    assert!(command < output, "{texts:?}");
    assert!(texts[output - 1].trim().is_empty(), "{texts:?}");
    assert!(texts.iter().any(|text| text.contains("all done")));
    assert!(!texts.iter().any(|text| text.contains(ENTRY_PLACEHOLDER)));
}

#[test]
fn an_entry_that_is_not_a_command_still_shows_the_placeholder() {
    let event = AgentEvent::AgentMessage {
        text: "hello".into(),
    };
    let texts = texts(&preview_lines(&view_of(&event), 80));
    assert!(texts.iter().any(|text| text.contains(ENTRY_PLACEHOLDER)));
}
