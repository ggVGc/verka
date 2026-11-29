use super::*;

#[test]
fn log_lives_beside_socket() {
    assert_eq!(
        path_for_socket(Path::new("/run/user/1000/styra/styra.sock")),
        PathBuf::from("/run/user/1000/styra/styra-tui.log")
    );
}

#[test]
fn formatter_fragments_become_one_record() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("styra-tui.log");
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap();
    let factory = LineWriterFactory::new(file);
    let mut writer = factory.make_writer();

    writer.write_all(b"first ").unwrap();
    writer.write_all(b"record\n").unwrap();
    drop(writer);

    assert_eq!(fs::read_to_string(path).unwrap(), "first record\n");
}

#[test]
fn panics_are_logged_with_a_backtrace() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("styra-tui.log");
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(LineWriterFactory::new(file))
        .finish();

    let previous = std::panic::take_hook();
    install_panic_hook(true);
    let caught = tracing::subscriber::with_default(subscriber, || {
        std::panic::catch_unwind(|| panic!("the navigator fell over"))
    });
    std::panic::set_hook(previous);

    assert!(caught.is_err());
    let log = fs::read_to_string(path).unwrap();
    assert!(log.contains("styra_tui::panic"), "{log}");
    assert!(log.contains("the navigator fell over"), "{log}");
    assert!(log.contains("logging/tests.rs"), "{log}");
    assert!(log.contains("backtrace="), "{log}");
}
