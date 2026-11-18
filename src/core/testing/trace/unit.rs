use super::*;

#[test]
fn explicit_socket_wins_over_the_runtime_dir() {
    assert_eq!(
        socket_path_from(Some("/run/gareth.sock"), Some("/run/user/1000")),
        PathBuf::from("/run/gareth.sock")
    );
}

#[test]
fn falls_back_to_the_runtime_dir() {
    assert_eq!(
        socket_path_from(None, Some("/run/user/1000")),
        PathBuf::from("/run/user/1000/gareth.trace.sock")
    );
}

#[test]
fn falls_back_to_the_default_socket() {
    assert_eq!(
        socket_path_from(None, None),
        PathBuf::from(DEFAULT_TRACE_SOCKET_PATH)
    );
}

#[test]
fn socket_errors_say_what_failed() {
    let err = TraceError::Socket {
        action: "bind",
        source: std::io::Error::from(std::io::ErrorKind::AddrInUse),
    };
    assert!(err.to_string().contains("bind"));
    assert!(err.to_string().contains("could not bind the trace socket"));
}
