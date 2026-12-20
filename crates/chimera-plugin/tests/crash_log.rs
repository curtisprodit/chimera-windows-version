//! A panic the host calls into without a guard aborts the host with no trace: the plugin writes each
//! panic's message and place to a file first (FL Studio, c0000409 in CHIMERA.clap).

#[test]
fn a_panic_is_written_to_the_crash_log() {
    let _plugin = chimera_plugin::Chimera::default();
    let marker = format!("crash-log test {}", std::process::id());
    let m = marker.clone();
    assert!(std::thread::spawn(move || panic!("{m}")).join().is_err());
    let log = std::fs::read_to_string(chimera_plugin::crash_log_path()).unwrap();
    assert!(log.contains(&marker), "{log}");
    assert!(log.contains("crash_log.rs"), "the place, not only the message");
}
