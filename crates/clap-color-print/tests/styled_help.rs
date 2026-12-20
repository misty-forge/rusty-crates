//! Integration tests for generated clap help.

use clap::{CommandFactory, Parser};
use clap_color_print::styled_help;
use color_print::cstr;

#[styled_help]
#[derive(Parser)]
struct Cli {
    /**
     * Enable <g>verbose</> output.
     *
     * Useful for <b>debugging</>.
     */
    #[arg(long, help_heading = "Output")]
    verbose: bool,

    /// Show a plain <PATH>.
    #[arg(long)]
    plain: bool,

    /// Ignore this <g>styled</> comment.
    #[arg(long, help("Use the explicit help"))]
    explicit_short: bool,

    /// Ignore this <g>styled</> comment too.
    #[arg(long, long_help = "Use the explicit long help")]
    explicit_long: bool,

    #[doc = "Show <g>details</>.\n    \n* First option\n* Second option"]
    #[arg(long)]
    details: bool,

    #[doc = "\n* Show <g>output</>.\n* Show input."]
    #[arg(long)]
    io: bool,

    /**
     * Show <g>status</>.
     */
    #[arg(long)]
    status: bool,
}

#[test]
fn renders_styled_short_and_long_help() {
    let command = Cli::command();
    let verbose = command
        .get_arguments()
        .find(|arg| arg.get_id() == "verbose")
        .expect("verbose argument");
    assert_eq!(
        verbose.get_help().map(ToString::to_string).as_deref(),
        Some("Enable verbose output")
    );

    let short = Cli::command().render_help().ansi().to_string();
    assert!(short.contains(cstr!("Enable <g>verbose</> output")));
    assert!(!short.contains("debugging"));
    assert!(!short.contains("First option"));

    let long = Cli::command().render_long_help().ansi().to_string();
    assert!(long.contains(cstr!("Enable <g>verbose</> output.")));
    assert!(long.contains(cstr!("Useful for <b>debugging</>.")));
    assert!(!long.contains("* Useful"));
    assert!(long.contains("* First option"));
    assert!(long.contains("* Second option"));
    assert!(long.contains(cstr!("* Show <g>output</>.")));
    assert!(long.contains("* Show input."));
    assert!(long.contains(cstr!("Show <g>status</>.")));
    assert!(!long.contains(cstr!("* Show <g>status</>.")));
}

#[test]
fn preserves_plain_doc_comments_and_explicit_help() {
    let command = Cli::command();
    let mut args = command.get_arguments();
    let plain = args
        .find(|arg| arg.get_id() == "plain")
        .expect("plain argument");
    assert_eq!(
        plain.get_help().map(ToString::to_string).as_deref(),
        Some("Show a plain <PATH>")
    );
    assert!(plain.get_long_help().is_none());

    let explicit_short = args
        .find(|arg| arg.get_id() == "explicit_short")
        .expect("explicit short-help argument");
    assert_eq!(
        explicit_short
            .get_help()
            .map(ToString::to_string)
            .as_deref(),
        Some("Use the explicit help")
    );
    let explicit_long = args
        .find(|arg| arg.get_id() == "explicit_long")
        .expect("explicit long-help argument");
    assert_eq!(
        explicit_long
            .get_long_help()
            .map(ToString::to_string)
            .as_deref(),
        Some("Use the explicit long help")
    );
}
