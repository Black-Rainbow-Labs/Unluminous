//! Agent-Tasks' entries in this machine's own keychain, over `unluminous_shell::services::keychain`.
//!
//! **A secret is never written into a settings file.** What Agent-Tasks writes down is the name of an entry; what is
//! in it never touches the disk through Unluminous. The Database plugin keeps its passwords through this too.

use unluminous_shell::product::Product;
use unluminous_shell::services::keychain::Keychain;

/// What the entries are filed under, so Agent-Tasks' own are told apart from everything else on the machine.
pub const SERVICE: &str = "unluminous-agent-tasks";

const KEYCHAIN: Keychain = Keychain { service: SERVICE, product: Product::UNLUMINOUS.name };

/// The secret called `name`, or `None` when there is none. Read when an agent is launched and never held.
pub fn read(name: &str) -> Option<String> {
    KEYCHAIN.read(name)
}

/// Write the secret called `name`, replacing whatever was there. An empty secret removes the entry.
pub fn write(name: &str, secret: &str) -> Result<(), String> {
    KEYCHAIN.write(name, secret)
}

/// Take the secret called `name` out of the keychain.
pub fn remove(name: &str) -> Result<(), String> {
    KEYCHAIN.remove(name)
}

/// True when there is a secret called `name`: what a Settings page draws, which never shows the value.
pub fn is_set(name: &str) -> bool {
    KEYCHAIN.is_set(name)
}
