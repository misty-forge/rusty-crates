//! Simple patterns with short texts, such as field names, shared by the benchmarks.

pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) pattern: &'static str,
    pub(crate) matching: &'static [&'static str],
    pub(crate) other: &'static [&'static str],
}

pub(crate) const CASES: &[Case] = &[
    Case {
        name: "Literal",
        pattern: "logger",
        matching: &["logger"],
        other: &["level", "logged", "message", "request-id"],
    },
    Case {
        name: "Trailing star",
        pattern: "_*",
        matching: &["_pid", "_SYSTEMD_UNIT", "_HOSTNAME", "_transport"],
        other: &["logger", "request-id", "level", "message"],
    },
    Case {
        name: "Trailing star",
        pattern: "log*",
        matching: &["logger", "log.file.path", "log-id", "logs"],
        other: &["level", "request-id", "_pid", "message"],
    },
    Case {
        name: "Leading star",
        pattern: "*id",
        matching: &["request-id", "_pid", "trace.id", "user_id"],
        other: &["logger", "_SYSTEMD_UNIT", "level", "identity"],
    },
    Case {
        name: "Middle star",
        pattern: "log*id",
        matching: &["log-id", "logger.id", "log.stream.id", "logid"],
        other: &["logger", "request-id", "level", "log.file.path"],
    },
    Case {
        name: "Question mark",
        pattern: "k?s.*",
        matching: &["k8s.pod", "k8s.namespace", "k3s.node", "k8s.pod.name"],
        other: &["logger", "kind", "k8s_pod", "request-id"],
    },
    Case {
        name: "Star alone",
        pattern: "*",
        matching: &["logger", "request-id", "_pid", "_SYSTEMD_UNIT"],
        other: &[],
    },
];
