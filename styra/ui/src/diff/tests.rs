use super::*;

fn text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

#[test]
fn hunk_cuts_show_context_without_coordinates() {
    for compact in [false, true] {
        let lines = diff_body_lines(
            "@@ -805,6 +847,7 @@ mod tests {\n+added\n@@ -900 +943 @@\n+next",
            None,
            compact,
        );
        assert_eq!(text(&lines[0]), "mod tests {");
        assert_eq!(text(&lines[1]), "847 +added");
        assert_eq!(text(&lines[2]), "┄┄┄");
        assert_eq!(text(&lines[3]), "943 +next");
    }
}

#[test]
fn signs_are_green_and_red_and_the_code_is_highlighted() {
    let lines = diff_body_lines(
        "@@ edit @@\n-fn old() -> u32 { 1 }\n+fn new() -> u32 { 2 }",
        Some("src/lib.rs"),
        false,
    );

    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1].spans[0].content.as_ref(), "-");
    assert_eq!(lines[1].spans[0].style.fg, Some(theme::DIFF_REMOVED_SIGN));
    // Removed code keeps the same syntax colors as added code.
    assert_eq!(lines[1].spans[1].content, lines[2].spans[1].content);
    assert_eq!(lines[1].spans[1].style.fg, lines[2].spans[1].style.fg);
    assert_eq!(lines[2].spans[0].content.as_ref(), "+");
    assert_eq!(lines[2].spans[0].style.fg, Some(theme::DIFF_ADDED_SIGN));
    assert!(lines[2].spans.len() > 3, "tokenized: {:?}", lines[2].spans);
    assert_eq!(text(&lines[2]), "+fn new() -> u32 { 2 }");
}

/// Padding a changed row to the panel's width fills it without pushing it
/// onto a second row where the preview wraps.
#[test]
fn a_filled_row_still_takes_one_row() {
    use ratatui::widgets::{Paragraph, Wrap};
    let mut lines = diff_body_lines("@@ edit @@\n-old\n+new", Some("notes.unknown"), false);
    fill_changed_rows(&mut lines, 30);

    assert_eq!(lines[1].width(), 30);
    assert_eq!(lines[2].width(), 30);
    assert_eq!(
        lines[0].width(),
        "edit".chars().count(),
        "headers are left alone"
    );
    let rows = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .line_count(30);
    assert_eq!(rows, 3);
}

/// Changed rows carry a faint band of their sign's hue; context and
/// headers do not. Code with no grammar is banded the same way.
#[test]
fn changed_rows_have_a_background_hint_and_context_does_not() {
    for path in [
        "src/lib.rs",
        "notes.unknown",
        "lib/example.ex",
        "test/example.exs",
    ] {
        let lines = diff_body_lines("@@ edit @@\n same\n-old\n+new", Some(path), false);

        assert_eq!(lines[0].style.bg, None, "{path}: header");
        assert_eq!(lines[1].style.bg, None, "{path}: context");
        assert_eq!(
            lines[2].style.bg,
            Some(theme::DIFF_REMOVED_BACKGROUND),
            "{path}"
        );
        assert_eq!(
            lines[3].style.bg,
            Some(theme::DIFF_ADDED_BACKGROUND),
            "{path}"
        );
    }
}

/// A file added or removed whole is all one kind of change, so its rows go
/// unbanded, still at full brightness and syntax highlighted, only the line
/// numbers and signs hinted; a modified file beside it keeps its bands.
#[test]
fn whole_file_changes_are_unbanded_but_highlighted() {
    let text = "diff --git a/new.rs b/new.rs\n\
                new file mode 100644\n\
                --- /dev/null\n\
                +++ b/new.rs\n\
                @@ -0,0 +1 @@\n\
                +fn new() {}\n\
                diff --git a/old.rs b/old.rs\n\
                deleted file mode 100644\n\
                --- a/old.rs\n\
                +++ /dev/null\n\
                @@ -1 +0,0 @@\n\
                -fn old() {}\n\
                diff --git a/kept.rs b/kept.rs\n\
                --- a/kept.rs\n\
                +++ b/kept.rs\n\
                @@ -1 +1 @@\n\
                -fn a() {}\n\
                +fn b() {}";
    let lines = diff_body_lines(text, None, false);
    let row = |code: &str| {
        lines
            .iter()
            .find(|line| self::text(line).ends_with(code))
            .unwrap()
    };

    for (code, sign, background) in [
        (
            "+fn new() {}",
            theme::DIFF_ADDED_SIGN,
            theme::DIFF_ADDED_BACKGROUND,
        ),
        (
            "-fn old() {}",
            theme::DIFF_REMOVED_SIGN,
            theme::DIFF_REMOVED_BACKGROUND,
        ),
    ] {
        let line = row(code);
        assert_eq!(line.style.bg, None, "{code}");
        assert!(
            line.spans[..2]
                .iter()
                .all(|span| span.style.bg == Some(background)),
            "{code}: {:?}",
            line.spans
        );
        assert!(
            line.spans[2..].iter().all(|span| span.style.bg.is_none()),
            "{code}"
        );
        // Not stretched into a band across the panel.
        let mut filled = vec![line.clone()];
        fill_changed_rows(&mut filled, 80);
        assert_eq!(filled[0], *line, "{code}");
        assert_eq!(line.spans[1].style.fg, Some(sign), "{code}");
        assert!(line.spans.len() > 3, "{code} highlighted: {:?}", line.spans);
    }
    // Removed code is not darkened when the whole file goes.
    let styles =
        |code: &str| -> Vec<Style> { row(code).spans[2..].iter().map(|span| span.style).collect() };
    assert_eq!(styles("-fn old() {}"), styles("+fn new() {}"));
    assert!(row("+fn b() {}").spans.len() > 3, "highlighted");
    assert_eq!(
        row("-fn a() {}").style.bg,
        Some(theme::DIFF_REMOVED_BACKGROUND)
    );
    assert_eq!(
        row("+fn b() {}").style.bg,
        Some(theme::DIFF_ADDED_BACKGROUND)
    );
}

#[test]
fn elixir_sources_and_scripts_are_highlighted_with_diff_cues() {
    for path in ["lib/example.ex", "test/example_test.exs"] {
        let lines = diff_body_lines(
            "@@ -1,2 +1,2 @@\n-def old, do: :old\n+def new, do: :new\n # comment",
            Some(path),
            false,
        );
        assert_eq!(text(&lines[1]), "1 -def old, do: :old");
        assert_eq!(text(&lines[2]), "1 +def new, do: :new");
        assert_eq!(text(&lines[3]), "2  # comment");
        assert_eq!(lines[1].spans[1].style.fg, Some(theme::DIFF_REMOVED_SIGN));
        assert_eq!(lines[2].spans[1].style.fg, Some(theme::DIFF_ADDED_SIGN));
        for line in &lines[1..=2] {
            assert!(line.spans.len() > 4, "tokenized {path}: {:?}", line.spans);
            assert!(line.spans[2..].iter().any(|span| {
                span.content.contains("def")
                    && span.style.fg != Some(theme::DIFF_ADDED_SIGN)
                    && span.style.fg != Some(theme::DIFF_REMOVED_SIGN)
            }));
        }
    }
}

#[test]
fn elixir_in_file_headers_preserves_blank_lines_and_multiline_strings() {
    let lines = diff_body_lines(
            "diff --git a/lib/example.ex b/lib/example.ex\n@@\n+message = \"\"\"\n+hello\n+\n+world\n+\"\"\"",
            None,
            true,
        );
    let texts: Vec<String> = lines.iter().map(text).collect();
    assert_eq!(
        texts,
        [
            "lib/example.ex",
            "┄┄┄",
            "+message = \"\"\"",
            "+hello",
            "+",
            "+world",
            "+\"\"\""
        ]
    );
    for index in [3, 5] {
        assert_eq!(lines[index].spans[0].style.fg, Some(theme::DIFF_ADDED_SIGN));
        assert_eq!(lines[index].spans[1].style.fg, Some(crate::palette::PEACH));
    }
}

/// Each file in a multi-file diff is highlighted as what it is, which only
/// its own header says.
#[test]
fn the_language_follows_the_file_headers() {
    let lines = diff_body_lines(
        "diff --git a/notes.txt b/notes.txt\n@@\n+plain words here\n\
             diff --git a/src/a.rs b/src/a.rs\n@@\n+let x = \"s\";",
        None,
        true,
    );

    let texts: Vec<String> = lines.iter().map(text).collect();
    assert_eq!(
        texts,
        [
            "notes.txt",
            "┄┄┄",
            "+plain words here",
            "src/a.rs",
            "┄┄┄",
            "+let x = \"s\";"
        ]
    );
    // Text has no grammar, so its added line keeps the plain text color.
    assert_eq!(lines[2].spans[1].style.fg, Some(theme::TEXT));
    assert!(lines[5].spans.len() > 3, "{:?}", lines[5].spans);
}

#[test]
fn compact_drops_context_and_file_metadata() {
    let diff = "diff --git a/f.rs b/f.rs\nindex 1..2 100644\n--- a/f.rs\n+++ b/f.rs\n\
                    @@ -1,3 +1,3 @@\n fn keep() {}\n-fn gone() {}\n+fn added() {}";
    let full: Vec<String> = diff_body_lines(diff, None, false)
        .iter()
        .map(text)
        .collect();
    assert_eq!(full.len(), 8);

    let compact: Vec<String> = diff_body_lines(diff, None, true).iter().map(text).collect();
    assert_eq!(
        compact,
        ["f.rs", "┄┄┄", "2 -fn gone() {}", "2 +fn added() {}"],
        "the hidden context still counts toward the numbers"
    );
}

/// A blank line of a file added or removed whole is hinted in its gutter
/// only, like the rest of the file, not banded across the panel.
#[test]
fn whole_file_blank_lines_are_unbanded() {
    for name in ["new.rs", "new.unknown"] {
        for (mode, from, to, hunk, sign) in [
            (
                "new",
                String::from("/dev/null"),
                format!("b/{name}"),
                "@@ -0,0 +1,3 @@",
                '+',
            ),
            (
                "deleted",
                format!("a/{name}"),
                String::from("/dev/null"),
                "@@ -1,3 +0,0 @@",
                '-',
            ),
        ] {
            let text = format!(
                "diff --git a/{name} b/{name}\n{mode} file mode 100644\n\
                 --- {from}\n+++ {to}\n{hunk}\n{sign}fn a() {{}}\n{sign}\n{sign}fn b() {{}}"
            );
            let lines = diff_body_lines(&text, None, false);
            let mut filled = lines.clone();
            fill_changed_rows(&mut filled, 80);
            let blank = lines
                .iter()
                .position(|line| self::text(line).trim_end().ends_with(sign))
                .unwrap();
            assert_eq!(filled[blank], lines[blank], "{name} {mode}");
            assert!(filled[blank].width() < 80, "{name} {mode}");
        }
    }
}

#[test]
fn diff_line_numbers_follow_hunk_positions_and_disappear_without_them() {
    for (case, diff, expected) in [
        (
            "mixed hunks leave an unpositioned hunk blank",
            "@@ -8,3 +8,4 @@\n a\n-b\n+c\n+d\n e\n@@ edit @@\n+f",
            vec![
                "┄┄┄",
                " 8  a",
                " 9 -b",
                " 9 +c",
                "10 +d",
                "11  e",
                "edit",
                "   +f",
            ],
        ),
        (
            "no positions means no number column",
            "@@ edit @@\n-a\n+b",
            vec!["edit", "-a", "+b"],
        ),
    ] {
        let texts: Vec<String> = diff_body_lines(diff, None, false)
            .iter()
            .map(text)
            .collect();
        assert_eq!(texts, expected, "{case}");
    }
}

#[test]
fn a_removed_line_that_looks_like_a_file_marker_stays_code() {
    let lines = diff_body_lines("@@\n--- a comment\n+x", Some("f.lua"), false);
    assert_eq!(lines[1].spans[0].content.as_ref(), "-");
}

#[test]
fn uppercase_extensions_keep_syntax_highlighting_in_snippets_and_headers() {
    let hunk = "@@ -1 +1 @@\n-let old = 1;\n+let new = 2;";
    let expected = diff_body_lines(hunk, Some("src/main.rs"), false);
    assert!(expected[1].spans.len() > 4, "Rust code is tokenized");
    assert_eq!(diff_body_lines(hunk, Some("src/main.RS"), false), expected);

    for header in [
        "diff --git a/src/main.RS b/src/main.RS",
        "+++ b/src/main.RS",
    ] {
        let lines = diff_body_lines(&format!("{header}\n{hunk}"), None, false);
        assert_eq!(&lines[1..], expected.as_slice());
    }
}

#[test]
fn an_extensionless_file_is_looked_up_by_name() {
    assert_eq!(language_of("build/Makefile").as_deref(), Some("Makefile"));
    assert_eq!(language_of("a/b.test.ts").as_deref(), Some("typescript"));
    assert_eq!(language_of(".bashrc").as_deref(), Some(".bashrc"));
}

#[test]
fn conf_files_are_ini_unless_their_name_has_a_grammar() {
    assert_eq!(language_of("etc/app.conf").as_deref(), Some("ini"));
    assert_eq!(language_of("etc/App.CONF").as_deref(), Some("ini"));
    assert_eq!(
        language_of("etc/nginx/nginx.conf").as_deref(),
        Some("nginx.conf")
    );
    assert_eq!(
        language_of("etc/resolv.conf").as_deref(),
        Some("resolv.conf")
    );
}

#[test]
fn a_conf_file_diff_is_highlighted() {
    let patch =
        "diff --git a/app.conf b/app.conf\n@@ -1,2 +1,2 @@\n [server]\n-port = 80\n+port = 8080\n";
    let lines = diff_body_lines(patch, Some("app.conf"), false);
    let added = lines
        .iter()
        .find(|line| line.spans.iter().any(|span| span.content.contains("8080")))
        .expect("the added line is drawn");
    let colors: std::collections::HashSet<_> = added
        .spans
        .iter()
        .filter_map(|span| span.style.fg)
        .collect();
    assert!(
        colors.len() > 2,
        "key, operator and value stand apart: {added:?}"
    );
}

#[test]
fn gutter_only_drops_bands_and_colors_numbers_as_signs() {
    let patch = "diff --git a/a.txt b/a.txt\nnew file mode 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -1,2 +1,2 @@\n same\n-old\n+new\n";
    let mut lines = diff_body_lines(patch, None, false);
    highlight_words(patch, &mut lines);
    gutter_highlights_only(patch, &mut lines);
    let bands = [theme::DIFF_ADDED_BACKGROUND, theme::DIFF_REMOVED_BACKGROUND];
    for line in &lines {
        assert!(!line.style.bg.is_some_and(|bg| bands.contains(&bg)));
        assert!(line
            .spans
            .iter()
            .all(|span| !span.style.bg.is_some_and(|bg| bands.contains(&bg))));
    }
    for (row, sign) in [(6, "-"), (7, "+")] {
        let spans = &lines[row].spans;
        assert_eq!(spans[1].content.as_ref(), sign);
        assert_eq!(spans[0].style, spans[1].style);
    }
    assert_eq!(lines[7].spans[0].style.fg, Some(theme::DIFF_ADDED_SIGN));
    // Context keeps its faded, unhinted number.
    assert_ne!(lines[5].spans[0].style.fg, Some(theme::DIFF_ADDED_SIGN));
    assert_eq!(text(&lines[5]), "1  same");
}
