use super::*;
#[test]
fn only_one_process_owner_can_lock_the_standalone_store() {
    let root = std::env::temp_dir().join(format!(
        "styra-standalone-lock-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&root).unwrap();

    let first = lock_standalone_store(&root).unwrap();
    let error = lock_standalone_store(&root).unwrap_err();
    assert!(error
        .to_string()
        .contains("another Styra standalone process"));

    drop(first);
    // Other tests may fork while `first` is open. A fork briefly inherits
    // the flock until exec closes the descriptor, so allow that handoff to
    // finish before asserting that ownership was released.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
    loop {
        match lock_standalone_store(&root) {
            Ok(lock) => {
                drop(lock);
                break;
            }
            Err(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(error) => panic!("standalone lock was not released: {error:#}"),
        }
    }
    std::fs::remove_dir_all(root).ok();
}
