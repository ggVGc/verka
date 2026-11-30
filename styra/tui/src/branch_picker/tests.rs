use super::*;

fn press(picker: &mut BranchPicker, code: KeyCode) -> BranchChoice {
    picker.handle_key(KeyEvent::from(code))
}

#[test]
fn typing_narrows_without_reordering_and_enter_picks_the_branch() {
    let mut picker = BranchPicker::base(
        Some("main (Workspace)"),
        None,
        vec!["z-new-topic".into(), "a-old-topic".into(), "other".into()],
        None,
    );
    assert_eq!(picker.rows[0], "Default (main (Workspace))");
    for c in "topic".chars() {
        press(&mut picker, KeyCode::Char(c));
    }
    let shown: Vec<_> = picker
        .list
        .matches(&picker.rows)
        .iter()
        .map(|m| m.index)
        .collect();
    assert_eq!(shown, vec![1, 2], "newest commit first, as listed");
    press(&mut picker, KeyCode::Down);
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Base(Some(branch)) if branch == "a-old-topic"
    ));
    picker.list.query = "nothing-matches".into();
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Stay
    ));
    assert!(matches!(
        press(&mut picker, KeyCode::Esc),
        BranchChoice::Cancel
    ));
}

#[test]
fn the_first_row_clears_the_choice_and_reopening_starts_on_it() {
    let branches = vec!["main".to_owned(), "topic".to_owned()];
    let mut picker = BranchPicker::base(None, None, branches.clone(), Some("topic"));
    assert_eq!(picker.list.selected_row(&picker.rows), Some(2));
    press(&mut picker, KeyCode::Up);
    press(&mut picker, KeyCode::Up);
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Base(None)
    ));
    let unlisted = BranchPicker::base(None, None, branches, Some("gone"));
    assert_eq!(unlisted.list.selected_row(&unlisted.rows), Some(0));
}

#[test]
fn the_workspace_branch_is_listed_first_below_the_default() {
    let branches = vec!["topic".to_owned(), "main".to_owned(), "old".to_owned()];
    let picker = BranchPicker::base(Some("main (Workspace)"), Some("main"), branches, None);
    assert_eq!(
        picker.rows,
        vec!["Default (main (Workspace))", "main", "topic", "old"]
    );
    let unlisted = BranchPicker::base(None, Some("gone"), vec!["topic".into()], None);
    assert_eq!(unlisted.rows, vec!["Default", "topic"]);
}

#[test]
fn retargeting_lists_previous_branches_first_and_leaves_out_the_current() {
    let previous = vec!["styra/first".to_owned(), "styra/second".to_owned()];
    let branches = vec![
        "main".to_owned(),
        "styra/now".to_owned(),
        "styra/first".to_owned(),
        "release".to_owned(),
    ];
    let mut picker = BranchPicker::retarget(&previous, branches, Some("styra/now"));
    assert_eq!(
        picker.rows,
        vec![
            "styra/second · previous branch",
            "styra/first · previous branch",
            "main",
            "release",
        ]
    );
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Restore(branch) if branch == "styra/second"
    ));
    for c in "rel".chars() {
        press(&mut picker, KeyCode::Char(c));
    }
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Retarget(branch) if branch == "release"
    ));
}

#[test]
fn comparing_a_new_interaction_lists_the_workspace_branch_first_below_head() {
    let branches = vec!["topic".to_owned(), "main".to_owned(), "old".to_owned()];
    let mut picker = BranchPicker::compare(String::new(), Some("main"), branches);
    assert_eq!(
        picker.rows,
        vec!["HEAD (uncommitted changes only)", "main", "topic", "old"]
    );
    press(&mut picker, KeyCode::Down);
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Compare { id, branch: Some(branch) } if id.is_empty() && branch == "main"
    ));
}

#[test]
fn comparing_an_interaction_offers_its_automatic_baseline_first() {
    let mut picker = BranchPicker::compare("styra-7".into(), None, vec!["main".into()]);
    assert_eq!(
        picker.rows,
        vec!["Automatic (integration target or first snapshot)", "main"]
    );
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Compare { id, branch: None } if id == "styra-7"
    ));
}
