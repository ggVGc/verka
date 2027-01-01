use super::*;
use crate::test_names as names;

fn workspace() -> Placeholders {
    Placeholders::default().with(Some(Path::new("/home/me/proj")), WORKSPACE)
}

#[test]
fn only_whole_paths_are_replaced() {
    let ws = workspace();
    assert_eq!(ws.apply("/home/me/proj"), "<ws>");
    assert_eq!(
        ws.apply("/home/me/proj → /home/me/proj/src (rw)"),
        "<ws> → <ws>/src (rw)"
    );
    assert_eq!(ws.apply("/home/me/project"), "/home/me/project");
    assert_eq!(ws.apply("/mnt/home/me/proj"), "/mnt/home/me/proj");
    assert_eq!(ws.apply("PWD=/home/me/proj:"), "PWD=<ws>:");
}

#[test]
fn a_worktree_is_named_under_its_own_placeholder() {
    let both = workspace().with(Some(Path::new("/store/workspaces/w1/worktrees")), WORKTREES);
    assert_eq!(
        both.apply(&format!(
            "/store/workspaces/w1/worktrees/{}/src · linked from /home/me/proj",
            names::linked()
        )),
        format!("<wt>/{}/src · linked from <ws>", names::linked()).as_str()
    );
}

#[test]
fn the_more_specific_of_two_nested_prefixes_wins() {
    let nested = workspace().with(Some(Path::new("/home/me/proj/.worktrees")), WORKTREES);
    assert_eq!(
        nested.apply(&format!("/home/me/proj/.worktrees/{}", names::linked())),
        format!("<wt>/{}", names::linked()).as_str()
    );
    assert_eq!(nested.apply("/home/me/proj/src"), "<ws>/src");
}
