use rsync_tui::linger;

#[test]
fn reads_linger_property() {
    assert_eq!(linger::parse("Linger=yes\n"), Some(true));
    assert_eq!(linger::parse("Linger=no\n"), Some(false));
    assert_eq!(linger::parse("Failed to get user: No such user\n"), None);
}

#[test]
fn disabled_linger_warns_with_enable_command() {
    let warning = linger::warning("Linger=no\n", "ana").unwrap();
    assert!(warning.contains("linger desativado"), "{warning}");
    assert!(warning.contains("loginctl enable-linger ana"), "{warning}");
}

#[test]
fn enabled_or_unknown_linger_does_not_warn() {
    assert!(linger::warning("Linger=yes\n", "ana").is_none());
    assert!(linger::warning("", "ana").is_none());
}
