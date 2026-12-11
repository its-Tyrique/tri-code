//! A stand-in ssh program for tests of ssh Environments. No real host is ever contacted.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::OnceLock;

use laravel::Application;

/// Records its arguments, then runs the remote command here, with `HOME` set to the destination's
/// home folder when one was given; or fails as ssh does when the destination is marked unreachable.
const STUB_SSH: &str = r#"#!/bin/sh
folder=$(dirname "$0")
arguments="$*"
while :; do
    case $1 in
        -o) shift 2 ;;
        -t) shift ;;
        *) break ;;
    esac
done
destination=$1
shift
printf '%s\n' "$arguments" > "$folder/calls/$destination"
if [ -e "$folder/unreachable/$destination" ]; then
    echo "ssh: connect to host $destination port 22: Connection refused" >&2
    exit 255
fi
if [ -e "$folder/chatty/$destination" ]; then
    echo "Welcome to $destination"
fi
if [ -e "$folder/homes/$destination" ]; then
    HOME=$(cat "$folder/homes/$destination")
    export HOME
fi
exec sh -c "$*"
"#;

fn stub_folder() -> &'static PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let folder = std::env::temp_dir().join(format!("tri-code-stub-ssh-{}", std::process::id()));
        for child in ["calls", "unreachable", "homes", "chatty"] {
            std::fs::create_dir_all(folder.join(child)).unwrap();
        }
        let program = folder.join("ssh");
        std::fs::write(&program, STUB_SSH).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        folder
    })
}

/// An app whose ssh Environments are reached through the stub.
pub fn stub_ssh() -> Application {
    let program = stub_folder().join("ssh");
    app::testing::configure()
        .with_env("SSH_PROGRAM", program.to_str().unwrap())
        .create()
}

pub fn mark_unreachable(destination: &str) {
    std::fs::write(stub_folder().join("unreachable").join(destination), "").unwrap();
}

/// Makes the destination greet every command on stdout first, as an rc file that echoes does.
pub fn make_chatty(destination: &str) {
    std::fs::write(stub_folder().join("chatty").join(destination), "").unwrap();
}

/// Makes `home` the destination's home folder, where `~` and relative paths start.
pub fn set_home(destination: &str, home: &str) {
    std::fs::write(stub_folder().join("homes").join(destination), home).unwrap();
}

/// The arguments ssh was last run with for `destination`.
pub fn last_ssh_call(destination: &str) -> String {
    std::fs::read_to_string(stub_folder().join("calls").join(destination))
        .unwrap()
        .trim_end()
        .to_owned()
}
