//! Starting pager processes and waiting for them to exit.

use pagepipe::Pager;

#[test]
fn pager_custom_nonexistent_binary_start_returns_error() {
    let result = Pager::custom(["/nonexistent/binary/pagepipe_test_abc123"]).start();
    assert!(matches!(result, Some(Err(_))));
}

#[cfg(unix)]
#[test]
fn pager_from_env_with_app_var_resolves_and_starts() {
    use std::io::Write;

    let result = Pager::from_env()
        .lookup_var("APP_PAGER")
        .with_env_provider(|v| {
            if v == "APP_PAGER" {
                Some("cat".to_string())
            } else {
                None
            }
        })
        .start();
    let mut pager = result
        .expect("should return Some")
        .expect("should start successfully");
    pager.flush().expect("flush should succeed");
    // drop closes stdin and waits for cat to exit
}

#[cfg(unix)]
#[test]
fn pager_process_dropped_without_explicit_wait() {
    let mut pager = Pager::custom(["cat"])
        .start()
        .expect("should return Some")
        .expect("should start successfully");
    let process = pager.detach_process().expect("detach should return Some");
    drop(pager); // closes stdin, signals EOF to cat
    drop(process); // PagerProcess::drop waits for cat to exit
}

#[cfg(unix)]
#[test]
fn pager_exit_result_signal_returns_none_for_normal_exit() {
    let mut pager = Pager::custom(["cat"])
        .start()
        .expect("should return Some")
        .expect("should start successfully");
    let mut process = pager.detach_process().expect("detach should return Some");
    drop(pager); // closes stdin
    let result = process.wait().expect("wait should succeed");
    assert_eq!(result.signal(), None);
    assert_eq!(result.exit_code(), Some(0));
    assert!(result.is_success());
}

#[cfg(unix)]
#[test]
fn pager_delivers_argv_environment_and_stdin_to_detached_child() {
    use std::io::Write;

    let command = [
        "sh",
        "-c",
        r#"test "$1" = 'argument with spaces' || exit 1
           test "$PAGEPIPE_TEST_VALUE" = 'child environment' || exit 2
           test "$PAGEPIPE_TEST_OTHER" = "second value" || exit 6
           IFS= read -r line || exit 3
           test "$line" = 'pager input' || exit 4
           if IFS= read -r line; then exit 5; fi
           exit 23"#,
        "pagepipe-test",
        "argument with spaces",
    ];
    let mut writer = Pager::custom(command)
        .with_env([
            ("PAGEPIPE_TEST_VALUE", "overridden"),
            ("PAGEPIPE_TEST_OTHER", "second value"),
        ])
        .with_env_var("PAGEPIPE_TEST_VALUE", "child environment")
        .start()
        .expect("explicit command returns a launch result")
        .expect("shell should start");
    let mut process = writer.detach_process().expect("child should detach");
    assert!(writer.detach_process().is_none());

    let monitor = std::thread::spawn(move || {
        let result = process.wait().expect("child should exit");
        let repeated = process
            .wait()
            .expect("exit status should still be available");
        assert_eq!(repeated.status, result.status);
        result
    });
    writeln!(writer, "pager input").expect("stdin should be writable");
    drop(writer);
    let result = monitor.join().expect("monitor should finish");

    assert_eq!(result.command, command);
    assert_eq!(result.exit_code(), Some(23));
    assert!(!result.is_success());
}

#[cfg(unix)]
#[test]
fn pager_exit_130_is_successful() {
    let mut writer = Pager::custom(["sh", "-c", "exit 130"])
        .start()
        .expect("explicit command returns a launch result")
        .expect("shell should start");
    let mut child = writer.detach_process().expect("child should detach");
    drop(writer);
    let result = child.wait().expect("child should exit");
    assert_eq!(result.exit_code(), Some(130));
    assert!(result.is_success());
}

#[cfg(unix)]
#[test]
fn pager_can_drop_detached_handle_before_writer() {
    use std::io::Write;

    let mut writer = Pager::custom(["sh", "-c", "IFS= read -r line"])
        .start()
        .expect("explicit command returns a launch result")
        .expect("shell should start");
    let process = writer.detach_process().expect("child should detach");
    drop(process);
    writeln!(writer, "still writable").expect("writer should remain open");
    drop(writer);
}
