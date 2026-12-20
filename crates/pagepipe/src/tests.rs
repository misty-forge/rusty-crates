use super::*;

#[test]
fn pager_from_env_creates_instance() {
    let pager = Pager::from_env();
    assert!(matches!(
        pager.origin,
        CommandOrigin::FromEnv { app_env_var: None }
    ));
}

#[test]
fn pager_env_var_sets_app_env_var() {
    let pager = Pager::from_env().lookup_var("APP_PAGER");
    assert!(
        matches!(pager.origin, CommandOrigin::FromEnv { app_env_var: Some(ref v) } if v == "APP_PAGER")
    );
}

#[test]
fn pager_custom_stores_command() {
    let pager = Pager::custom(["less", "-R"]);
    assert!(
        matches!(pager.origin, CommandOrigin::Custom { ref command } if command == &["less", "-R"])
    );
}

#[test]
fn pager_custom_empty_command_start_returns_error() {
    let result = Pager::custom([] as [&str; 0]).start();
    assert!(matches!(result, Some(Err(ref e)) if e.kind() == io::ErrorKind::InvalidInput));
}

#[test]
fn pager_from_env_whitespace_only_pager_returns_none() {
    let result = Pager::from_env()
        .with_env_provider(|_| Some(" ".to_string()))
        .start();
    assert!(result.is_none());
}

#[test]
fn pager_resolves_application_override_before_pager_fallback() {
    for (app, expected) in [
        (None, "fallback"),
        (Some(""), "fallback"),
        (Some("override"), "override"),
    ] {
        let pager = Pager::from_env().with_env_provider(move |name| match name {
            "APP_PAGER" => app.map(str::to_owned),
            "PAGER" => Some("fallback".to_owned()),
            _ => None,
        });
        let (exe, args) = pager.resolve(Some("APP_PAGER")).expect("pager configured");
        assert_eq!(exe, PathBuf::from(expected));
        assert!(args.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn pager_reaps_detached_child_in_either_drop_order() {
    for drop_writer_first in [true, false] {
        let mut writer = Pager::custom(["cat"])
            .start()
            .expect("explicit command returns a launch result")
            .expect("cat should start");
        let child = writer.detach_process().expect("child should detach");
        let pid = libc::pid_t::try_from(child.child.as_ref().expect("child is available").id())
            .expect("child PID fits pid_t");

        if drop_writer_first {
            drop(writer);
            drop(child);
        } else {
            drop(child);
            drop(writer);
        }

        // SAFETY: pid is the positive PID of our direct child. No status buffer is needed.
        let result = unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
        let error = io::Error::last_os_error();
        if result == 0 {
            // SAFETY: The previous call confirmed this is still our unwaited child,
            // so the OS cannot have reused its PID.
            if unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
                loop {
                    // SAFETY: pid is our direct child and no status buffer is needed.
                    let reaped = unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) };
                    if reaped != -1
                        || io::Error::last_os_error().raw_os_error() != Some(libc::EINTR)
                    {
                        break;
                    }
                }
            }
        }
        assert_eq!(result, -1, "pager drop should have reaped the child");
        assert_eq!(error.raw_os_error(), Some(libc::ECHILD));
    }
}
