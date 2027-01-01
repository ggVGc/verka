use super::*;
use crate::test_names as names;

fn temp_dir(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("styra-workspace-{tag}-{}", new_id(now_ms())));
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn deletion_hides_and_blocks_a_workspace_until_restored_without_removing_files() {
    let store = temp_dir("delete-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("delete-host");
    let workspace = storage
        .create_workspace(&host, Some("preserved".into()), None)
        .unwrap();
    let session = workspace.path.join("sessions/session-1");
    std::fs::create_dir_all(&session).unwrap();
    std::fs::write(session.join("journal.jsonl"), "preserved history").unwrap();
    let worktrees = workspace
        .path
        .join(format!("worktrees/{}", names::linked()));
    std::fs::create_dir_all(&worktrees).unwrap();
    std::fs::write(worktrees.join("uncommitted"), "preserved changes").unwrap();
    storage
        .change_launch(&workspace.id, WorkspaceLaunchChange::SetNetwork(Some(true)))
        .unwrap();

    storage.delete_workspace(&workspace.id).unwrap();
    assert!(storage.list_workspaces().unwrap().is_empty());
    assert!(storage.workspace_for_path(&host).unwrap().is_none());
    assert_eq!(
        storage.list_deleted_workspaces().unwrap()[0].id,
        workspace.id
    );
    assert!(storage.workspace(&workspace.id).is_err());
    assert!(storage.access_workspace(&workspace.id).is_err());
    assert!(storage
        .rename_workspace(&workspace.id, Some("hidden"))
        .is_err());
    assert!(storage.set_host_path(&workspace.id, &host).is_err());
    assert!(storage.set_git_repository(&workspace.id, None).is_err());
    assert!(storage.workspace_launch(&workspace.id).is_err());
    assert!(storage
        .change_launch(&workspace.id, WorkspaceLaunchChange::SetNetwork(None))
        .is_err());
    assert_eq!(
        std::fs::read_to_string(session.join("journal.jsonl")).unwrap(),
        "preserved history"
    );
    assert_eq!(
        std::fs::read_to_string(worktrees.join("uncommitted")).unwrap(),
        "preserved changes"
    );

    let restored = storage.restore_workspace(&workspace.id).unwrap();
    assert_eq!(restored.id, workspace.id);
    assert_eq!(restored.name, workspace.name);
    assert_eq!(restored.host_path, workspace.host_path);
    assert_eq!(restored.session_count, 1);
    assert_eq!(restored.launch.network, Some(true));
    assert!(storage.list_deleted_workspaces().unwrap().is_empty());
    assert_eq!(
        storage.workspace_for_path(&host).unwrap().unwrap().id,
        workspace.id
    );
    assert!(storage.restore_workspace(&workspace.id).is_err());
    std::fs::remove_dir_all(store).unwrap();
    std::fs::remove_dir_all(host).unwrap();
}

#[test]
fn creates_and_lists_distinct_workspaces_for_the_same_host_path() {
    let store = temp_dir("store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("host");
    let first = storage
        .create_workspace(&host, Some("first".into()), None)
        .unwrap();
    let second = storage
        .create_workspace(&host, Some("second".into()), None)
        .unwrap();

    assert_ne!(first.id, second.id);
    assert_eq!(first.host_path, host.canonicalize().unwrap());
    assert!(first.path.join("workspace.json").is_file());
    assert!(first.path.join("sessions").is_dir());
    assert!(!first.path.join("worktrees").exists());

    let listed = storage.list_workspaces().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].id, second.id);
    assert_eq!(
        storage.workspace(&first.id).unwrap().name.as_deref(),
        Some("first")
    );

    storage.access_workspace(&first.id).unwrap();
    let listed = storage.list_workspaces().unwrap();
    assert_eq!(listed[0].id, first.id);
    assert_eq!(listed[1].id, second.id);

    std::fs::remove_dir_all(store).unwrap();
    std::fs::remove_dir_all(host).unwrap();
}

/// A stored policy is the Workspace's, so it has to survive everything
/// else that rewrites the metadata around it.
#[test]
fn a_stored_launch_policy_outlives_other_metadata_edits() {
    let store = temp_dir("launch-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("launch-host");
    let workspace = storage.create_workspace(&host, None, None).unwrap();
    assert!(workspace.launch.is_empty());

    let launch = LaunchPolicy {
        network: Some(true),
        writable_workspace: None,
        templates: vec!["rust".into()],
        mounts: vec![crate::protocol::LaunchMount {
            source: PathBuf::from("/srv/corpus"),
            destination: Some(PathBuf::from("/mnt/corpus")),
            writable: false,
        }],
        // A Workspace policy has no layer below it to ignore, so this is
        // dropped rather than stored as a contradiction.
        ignore_workspace: true,
        run: Some("cargo run --release".into()),
        test: None,
    };
    let stored = storage
        .change_launch(
            &workspace.id,
            WorkspaceLaunchChange::Replace(launch.clone()),
        )
        .unwrap();
    assert!(!stored.ignore_workspace);
    assert_eq!(stored.templates, launch.templates);

    // Each field is edited on its own too, against the latest stored copy
    // rather than a client's cached one.
    let stored = storage
        .change_launch(
            &workspace.id,
            WorkspaceLaunchChange::SetWritableWorkspace(Some(false)),
        )
        .unwrap();
    assert!(!stored.grants_writable_workspace());
    assert_eq!(stored.templates, launch.templates, "the rest is untouched");

    let stored = storage
        .change_launch(
            &workspace.id,
            WorkspaceLaunchChange::SetCommand {
                action: crate::protocol::ProjectAction::Test,
                command: Some("cargo nextest run".into()),
            },
        )
        .unwrap();
    assert_eq!(stored.test.as_deref(), Some("cargo nextest run"));
    assert_eq!(stored.run, launch.run, "the other action is untouched");
    // A blank command is no command: the templates' default applies again.
    let stored = storage
        .change_launch(
            &workspace.id,
            WorkspaceLaunchChange::SetCommand {
                action: crate::protocol::ProjectAction::Test,
                command: Some("  ".into()),
            },
        )
        .unwrap();
    assert_eq!(stored.test, None);

    // The access bump the picker relies on rewrites `workspace.json`;
    // it is not allowed to drop the policy.
    storage.access_workspace(&workspace.id).unwrap();
    let reread = storage.workspace(&workspace.id).unwrap();
    assert_eq!(reread.launch.mounts, launch.mounts);
    assert_eq!(reread.launch.network, Some(true));

    std::fs::remove_dir_all(store).ok();
    std::fs::remove_dir_all(host).ok();
}

#[test]
fn renaming_a_workspace_persists_and_a_blank_name_restores_the_fallback() {
    let store = temp_dir("rename-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("rename-host");
    let workspace = storage.create_workspace(&host, None, None).unwrap();

    let renamed = storage
        .rename_workspace(&workspace.id, Some(" payments "))
        .unwrap();
    assert_eq!(renamed.name.as_deref(), Some("payments"));
    assert_eq!(
        storage.workspace(&workspace.id).unwrap().name.as_deref(),
        Some("payments")
    );

    let cleared = storage
        .rename_workspace(&workspace.id, Some("   "))
        .unwrap();
    assert_eq!(cleared.name, None);
    assert_eq!(storage.workspace(&workspace.id).unwrap().name, None);

    std::fs::remove_dir_all(store).ok();
    std::fs::remove_dir_all(host).ok();
}

#[test]
fn moving_a_workspace_keeps_its_identity_and_finds_it_from_the_new_directory() {
    let store = temp_dir("move-store");
    let storage = Store::filesystem(&store);
    let old_host = temp_dir("move-old-host");
    let new_host = temp_dir("move-new-host");
    let workspace = storage
        .create_workspace(&old_host, Some("moved".into()), None)
        .unwrap();

    let moved = storage.set_host_path(&workspace.id, &new_host).unwrap();
    assert_eq!(moved.id, workspace.id);
    assert_eq!(moved.name.as_deref(), Some("moved"));
    assert_eq!(moved.host_path, new_host.canonicalize().unwrap());
    assert_eq!(
        storage.workspace(&workspace.id).unwrap().host_path,
        moved.host_path
    );
    assert_eq!(
        storage
            .workspace_for_path(&new_host)
            .unwrap()
            .map(|found| found.id),
        Some(workspace.id.clone())
    );
    assert!(storage.workspace_for_path(&old_host).unwrap().is_none());

    // A directory that is missing, relative, or a file is refused, and the
    // stored directory is left as it was.
    assert!(storage
        .set_host_path(&workspace.id, &new_host.join("missing"))
        .is_err());
    assert!(storage
        .set_host_path(&workspace.id, Path::new("src"))
        .is_err());
    let file = new_host.join("file");
    std::fs::write(&file, "").unwrap();
    assert!(storage.set_host_path(&workspace.id, &file).is_err());
    assert_eq!(
        storage.workspace(&workspace.id).unwrap().host_path,
        moved.host_path
    );

    std::fs::remove_dir_all(store).ok();
    std::fs::remove_dir_all(old_host).ok();
    std::fs::remove_dir_all(new_host).ok();
}

/// Metadata written before Workspaces carried a policy must still read, as
/// the empty policy: those launches ran on their own inputs alone.
#[test]
fn old_metadata_defaults_optional_features_to_off() {
    let store = temp_dir("legacy-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("legacy-host");
    let workspace = storage.create_workspace(&host, None, None).unwrap();
    let meta_path = workspace.path.join(WORKSPACE_META_FILE);
    let mut json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&meta_path).unwrap()).unwrap();
    json.as_object_mut().unwrap().remove("launch");
    json.as_object_mut().unwrap().remove("deleted");
    std::fs::write(&meta_path, serde_json::to_string(&json).unwrap()).unwrap();

    let reread = storage.workspace(&workspace.id).unwrap();
    assert!(reread.launch.is_empty());

    std::fs::remove_dir_all(store).ok();
    std::fs::remove_dir_all(host).ok();
}

#[test]
fn a_directory_finds_the_innermost_workspace_over_it() {
    let store = temp_dir("for-path-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("for-path-host");
    let nested = host.join("crates/inner");
    std::fs::create_dir_all(host.join("src/deep")).unwrap();
    std::fs::create_dir_all(&nested).unwrap();
    let outer = storage
        .create_workspace(&host, Some("outer".into()), None)
        .unwrap();

    assert_eq!(
        storage.workspace_for_path(&host).unwrap().unwrap().id,
        outer.id
    );
    assert_eq!(
        storage
            .workspace_for_path(&host.join("src/deep"))
            .unwrap()
            .unwrap()
            .id,
        outer.id
    );

    // A Workspace over a subdirectory is not shadowed by the one above it.
    let inner = storage
        .create_workspace(&nested, Some("inner".into()), None)
        .unwrap();
    assert_eq!(
        storage.workspace_for_path(&nested).unwrap().unwrap().id,
        inner.id
    );
    assert_eq!(
        storage.workspace_for_path(&host).unwrap().unwrap().id,
        outer.id
    );

    // Two Workspaces over one directory: the most recently accessed wins,
    // the order the pickers show them in.
    let sibling = storage
        .create_workspace(&host, Some("sibling".into()), None)
        .unwrap();
    assert_eq!(
        storage.workspace_for_path(&host).unwrap().unwrap().id,
        sibling.id
    );
    storage.access_workspace(&outer.id).unwrap();
    assert_eq!(
        storage.workspace_for_path(&host).unwrap().unwrap().id,
        outer.id
    );

    // A directory no Workspace covers is an ordinary empty answer; one
    // that does not exist is the caller's mistake.
    let elsewhere = temp_dir("for-path-elsewhere");
    assert!(storage.workspace_for_path(&elsewhere).unwrap().is_none());
    assert!(storage.workspace_for_path(&host.join("missing")).is_err());
    assert!(storage.workspace_for_path(Path::new("src")).is_err());

    std::fs::remove_dir_all(store).ok();
    std::fs::remove_dir_all(host).ok();
    std::fs::remove_dir_all(elsewhere).ok();
}

#[test]
fn the_latest_interaction_time_is_kept_and_only_moves_forward() {
    let store = temp_dir("interaction-store");
    let storage = Store::filesystem(&store);
    let host = temp_dir("interaction-host");
    let workspace = storage.create_workspace(&host, None, None).unwrap();
    assert_eq!(workspace.last_interaction_at_ms, 0);

    storage.record_interaction(&workspace.id, 200).unwrap();
    assert_eq!(
        storage
            .workspace(&workspace.id)
            .unwrap()
            .last_interaction_at_ms,
        200
    );
    // A report older than the stored time leaves it alone.
    storage.record_interaction(&workspace.id, 100).unwrap();
    assert_eq!(
        storage
            .workspace(&workspace.id)
            .unwrap()
            .last_interaction_at_ms,
        200
    );
    // Other metadata writes keep it.
    storage.access_workspace(&workspace.id).unwrap();
    storage
        .rename_workspace(&workspace.id, Some("renamed"))
        .unwrap();
    assert_eq!(
        storage
            .workspace(&workspace.id)
            .unwrap()
            .last_interaction_at_ms,
        200
    );

    std::fs::remove_dir_all(store).unwrap();
    std::fs::remove_dir_all(host).unwrap();
}
