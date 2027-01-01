use super::*;
use crate::test_names as names;

fn press(picker: &mut BranchPicker, code: KeyCode) -> BranchChoice {
    picker.handle_key(KeyEvent::from(code))
}

#[test]
fn typing_narrows_without_reordering_and_enter_picks_the_branch() {
    let first = format!("{}-{}", names::current(), names::topic());
    let second = format!("{}-{}", names::previous(), names::topic());
    let mut picker = BranchPicker::base(
        Some(format!("{} (Workspace)", names::base()).as_str()),
        None,
        vec![first, second.clone(), names::other().into()],
        None,
    );
    assert_eq!(
        picker.rows[0],
        format!("Default ({} (Workspace))", names::base()).as_str()
    );
    for c in names::topic().chars() {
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
        BranchChoice::Base(Some(branch)) if branch == second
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
    let branches = vec![names::base().to_owned(), names::topic().to_owned()];
    let mut picker = BranchPicker::base(None, None, branches.clone(), Some(names::topic()));
    assert_eq!(picker.list.selected_row(&picker.rows), Some(2));
    press(&mut picker, KeyCode::Up);
    press(&mut picker, KeyCode::Up);
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Base(None)
    ));
    let unlisted = BranchPicker::base(None, None, branches, Some(names::missing()));
    assert_eq!(unlisted.list.selected_row(&unlisted.rows), Some(0));
}

#[test]
fn the_workspace_branch_is_listed_first_below_the_default() {
    let branches = vec![
        names::topic().to_owned(),
        names::base().to_owned(),
        names::previous().to_owned(),
    ];
    let picker = BranchPicker::base(
        Some(format!("{} (Workspace)", names::base()).as_str()),
        Some(names::base()),
        branches,
        None,
    );
    assert_eq!(
        picker.rows,
        vec![
            format!("Default ({} (Workspace))", names::base()).as_str(),
            names::base(),
            names::topic(),
            names::previous()
        ]
    );
    let unlisted = BranchPicker::base(
        None,
        Some(names::missing()),
        vec![names::topic().into()],
        None,
    );
    assert_eq!(unlisted.rows, vec!["Default", names::topic()]);
}

#[test]
fn retargeting_lists_previous_branches_first_and_leaves_out_the_current() {
    let previous = vec![names::source().to_owned(), names::child().to_owned()];
    let branches = vec![
        names::base().to_owned(),
        names::current().to_owned(),
        names::source().to_owned(),
        names::target().to_owned(),
    ];
    let mut picker = BranchPicker::retarget(&previous, branches, Some(names::current()));
    assert_eq!(
        picker.rows,
        vec![
            format!("{} · previous branch", names::child()).as_str(),
            format!("{} · previous branch", names::source()).as_str(),
            names::base(),
            names::target(),
        ]
    );
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Restore(branch) if branch == names::child()
    ));
    for c in names::target()[..3].chars() {
        press(&mut picker, KeyCode::Char(c));
    }
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Retarget(branch) if branch == names::target()
    ));
}

#[test]
fn comparing_a_new_interaction_lists_the_workspace_branch_first_below_head() {
    let branches = vec![
        names::topic().to_owned(),
        names::base().to_owned(),
        names::previous().to_owned(),
    ];
    let mut picker = BranchPicker::compare(String::new(), Some(names::base()), branches);
    assert_eq!(
        picker.rows,
        vec![
            "HEAD (uncommitted changes only)",
            names::base(),
            names::topic(),
            names::previous()
        ]
    );
    press(&mut picker, KeyCode::Down);
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Compare { id, branch: Some(branch) } if id.is_empty() && branch == names::base()
    ));
}

#[test]
fn comparing_an_interaction_offers_its_automatic_baseline_first() {
    let mut picker = BranchPicker::compare("styra-7".into(), None, vec![names::base().into()]);
    assert_eq!(
        picker.rows,
        vec![
            "Automatic (integration target or first snapshot)",
            names::base()
        ]
    );
    assert!(matches!(
        press(&mut picker, KeyCode::Enter),
        BranchChoice::Compare { id, branch: None } if id == "styra-7"
    ));
}
