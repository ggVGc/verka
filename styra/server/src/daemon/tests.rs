use super::*;

#[test]
fn default_socket_directory_and_socket_are_private() {
    let root =
        std::env::temp_dir().join(format!("styra-server-permissions-{}", std::process::id()));
    std::fs::remove_dir_all(&root).ok();
    let socket = root.join("styra/styra.sock");
    let listener = bind_socket(&socket, true).unwrap();

    let directory_mode = std::fs::metadata(socket.parent().unwrap())
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    let socket_mode = std::fs::metadata(&socket).unwrap().permissions().mode() & 0o777;
    assert_eq!(directory_mode, 0o700);
    assert_eq!(socket_mode, 0o600);

    drop(listener);
    std::fs::remove_dir_all(root).ok();
}
