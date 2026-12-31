use super::*;
#[test]
fn runtime_directory_has_no_persistent_fallback() {
    assert_eq!(
        runtime_home(Some("/run/user/1000".into())),
        Some(PathBuf::from("/run/user/1000"))
    );
    assert_eq!(runtime_home(None), None);
    assert_eq!(runtime_home(Some(OsString::new())), None);
}
