use laravel::config::Section;
use laravel::time::ExactDuration;

/// How ssh Environments are reached.
#[derive(Debug, Clone, Section)]
pub struct Ssh {
    /// The ssh program; tests point it at a stub script so no real host is needed.
    #[env("SSH_PROGRAM", default = "ssh")]
    pub program: String,

    /// How long ssh waits for a host to answer before giving up.
    #[env("SSH_CONNECT_TIMEOUT", seconds, default = 5)]
    pub connect_timeout: ExactDuration,
}
