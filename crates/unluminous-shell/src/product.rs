//! Which application this is: its name, where it keeps its settings, what its environment variables start with
//! and where it looks for updates.
//!
//! Every one of these was a literal while this code was part of Unluminous. They are one value now, so that a
//! second application built on this crate has a name, a settings folder and a keychain service of its own.
//!
//! **What touches the disk or a secret takes the product as an argument** (`services::disk::settings_folder`,
//! `services::crash_log::install`, `services::keychain::Keychain`), so an application that forgets to say which
//! one it is cannot write into another one's folder. What is only read while drawing or measuring, the name on
//! the application menu and the prefix of an environment variable, asks [`current`], which is what [`install`]
//! was given. [`crate::window::run`] installs the product it is handed.

use std::sync::OnceLock;

/// Where an application asks which versions of itself there are. Every field is a whole address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateUrls {
    /// The newest stable version, on the application's own site.
    pub latest: &'static str,
    /// Every version on the stable channel.
    pub stable: &'static str,
    /// Every version on the nightly channel.
    pub nightly: &'static str,
    /// The same question asked of GitHub, when the site does not answer.
    pub github: &'static str,
    /// The page a person is sent to when a version cannot be installed in place.
    pub page: &'static str,
}

/// One application built on this crate.
#[derive(Debug, Clone, Copy)]
pub struct Product {
    /// What a person reads: the window's title, the application menu, the two built in themes' names.
    pub name: &'static str,
    /// The same in lower case with no space, for keys and file names: `unluminous/dark`, `~/.config/unluminous`.
    pub id: &'static str,
    /// What an environment variable of this application starts with, without the underscore.
    pub env_prefix: &'static str,
    /// The version, as `Cargo.toml` has it.
    pub version: &'static str,
    /// The mark the application menu is drawn with, a square PNG 512 pixels across.
    pub mark: &'static [u8],
    pub updates: UpdateUrls,
}

impl Product {
    /// Unluminous, which is what this crate was taken out of and what it answers as until something else is
    /// installed.
    pub const UNLUMINOUS: Product = Product {
        name: "Unluminous",
        id: "unluminous",
        env_prefix: "UNLUMINOUS",
        version: env!("CARGO_PKG_VERSION"),
        mark: include_bytes!("../icons/logo/logo.png"),
        updates: UpdateUrls {
            latest: "https://unluminous.com/releases/latest.json",
            stable: "https://unluminous.com/releases/stable.json",
            nightly: "https://unluminous.com/releases/nightly.json",
            github: "https://api.github.com/repos/Black-Rainbow-Labs/Unluminous/releases/latest",
            page: "https://unluminous.com/#install",
        },
    };

    /// The full name of one of this application's environment variables: `UNLUMINOUS_SCHEDULING`.
    /// @param name - the part after the prefix
    pub fn variable_name(&self, name: &str) -> String {
        format!("{}_{name}", self.env_prefix)
    }
}

static CURRENT: OnceLock<Product> = OnceLock::new();

/// Say which application this process is. The first call decides; a later one changes nothing.
/// @param product - the application
pub fn install(product: Product) {
    let _ = CURRENT.set(product);
}

/// The application this process is, which is Unluminous until [`install`] has been called.
pub fn current() -> &'static Product {
    CURRENT.get().unwrap_or(&Product::UNLUMINOUS)
}

/// Read one of this application's environment variables.
/// @param name - the part after the prefix, such as `SCHEDULING`
pub fn variable(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(current().variable_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_carries_the_products_prefix() {
        let other = Product { env_prefix: "OTHER", ..Product::UNLUMINOUS };
        assert_eq!(other.variable_name("SCHEDULING"), "OTHER_SCHEDULING");
        assert_eq!(Product::UNLUMINOUS.variable_name("SCHEDULING"), "UNLUMINOUS_SCHEDULING");
    }
}
