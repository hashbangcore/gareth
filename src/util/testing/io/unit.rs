use super::*;
use std::io::Cursor;

#[test]
fn reads_piped_content() {
    assert_eq!(read_stdin(Cursor::new("hello\n")).unwrap(), "hello\n");
    assert_eq!(read_stdin(Cursor::new("")).unwrap(), "");
}

#[test]
fn rejects_invalid_utf8_instead_of_panicking() {
    let err = read_stdin(Cursor::new([0xff, 0xfe])).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}
