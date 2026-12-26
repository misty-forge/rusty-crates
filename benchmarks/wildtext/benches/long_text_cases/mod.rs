//! Patterns with several stars and texts such as log messages, shared by the benchmarks.

pub(crate) struct Case {
    pub(crate) name: &'static str,
    pub(crate) pattern: &'static str,
    pub(crate) matching: [&'static str; 2],
    pub(crate) other: [&'static str; 2],
}

pub(crate) const CASES: &[Case] = &[
    Case {
        name: "Multiple stars",
        pattern: "*prod*worker*error*",
        matching: [
            "cluster-prod-02 service=worker level=error retry=3",
            "cluster-prod-11 service=worker-pool level=error code=42",
        ],
        other: [
            "cluster-prod-02 service=worker level=info retry=3",
            "cluster-dev-01 service=worker level=error retry=3",
        ],
    },
    Case {
        name: "UTF-8 literals",
        pattern: "*東京*警告*",
        matching: ["地域=東京 状態=警告 継続中", "地域=東京 状態=重大警告"],
        other: ["地域=東京 状態=正常 継続中", "地域=大阪 状態=警告 継続中"],
    },
];
