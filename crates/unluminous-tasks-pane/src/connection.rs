//! Where a board is and how the application proves who it is to it.
//!
//! The address and the credential are the application's to give. The secret is held for as long as the connection is and
//! is never written down or printed here: `Debug` says which kind it is and nothing about it.

use std::sync::Arc;

use tasks_client::{Credential, TasksClient};

use crate::service_board::ServiceBoard;

/// Asks the window to draw again.
pub type Waker = Arc<dyn Fn() + Send + Sync + 'static>;

/// How an application authenticates with a board.
#[derive(Clone, PartialEq, Eq)]
pub enum Authentication {
    /// The machine secret of a board on this computer.
    Machine(String),
    /// The session a password sign in answered.
    Session(String),
}

impl std::fmt::Debug for Authentication {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(match self {
            Authentication::Machine(_) => "Machine(..)",
            Authentication::Session(_) => "Session(..)",
        })
    }
}

impl Authentication {
    /// The secret itself, for the request that carries it.
    pub fn secret(&self) -> &str {
        match self {
            Authentication::Machine(secret) | Authentication::Session(secret) => secret,
        }
    }

    /// Whether this is a password session, which a terminal presents as a bearer token.
    pub fn is_a_session(&self) -> bool {
        matches!(self, Authentication::Session(_))
    }

    /// The credential the client sends.
    fn credential(&self) -> Credential {
        match self {
            Authentication::Machine(secret) => Credential::Machine(secret.clone()),
            Authentication::Session(token) => Credential::Session(token.clone()),
        }
    }
}

/// A board and the way in to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// The board's address, such as `http://127.0.0.1:8091`, with no slash at the end.
    pub address: String,
    pub authentication: Authentication,
}

impl Connection {
    /// A board at an address.
    /// @param address - the board's address
    /// @param authentication - how to authenticate with it
    pub fn new(address: &str, authentication: Authentication) -> Self {
        Self { address: address.trim().trim_end_matches('/').to_owned(), authentication }
    }

    /// The board on this computer.
    /// @param port - its port on loopback
    /// @param secret - the machine secret it wrote down
    pub fn on_this_computer(port: u16, secret: &str) -> Self {
        Self::new(&format!("http://127.0.0.1:{port}"), Authentication::Machine(secret.to_owned()))
    }

    /// Sign in to a board with a password and answer the connection the session opens. The password is used for this
    /// one request and is not kept.
    /// @param address - the board's address
    /// @param username - the account
    /// @param password - its password
    /// @param product - the application's name, which the board shows in its list of sessions
    pub fn sign_in(
        address: &str,
        username: &str,
        password: &str,
        product: &str,
    ) -> Result<Self, String> {
        let address = address.trim().trim_end_matches('/');
        let computer = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "a desktop".to_owned());
        let answer = TasksClient::anonymous(address)
            .login(username, password, &format!("{product} on {computer}"))
            .map_err(|problem| format!("signing in to {address} failed: {problem}"))?;
        Ok(Self::new(address, Authentication::Session(answer.token)))
    }

    /// A client for the board. Every change made with it is a person's, and the board records it as one.
    pub fn client(&self) -> TasksClient {
        TasksClient::new(&self.address, self.authentication.credential()).acting_for_person()
    }

    /// Read the board and start listening to its changes.
    /// @param wake - asks the window to draw again, called when the board says it changed
    pub fn open(&self, wake: Option<Waker>) -> Result<ServiceBoard, String> {
        ServiceBoard::open(self.clone(), wake)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection ends up in a failed assertion or a log line sooner or later, and the secret must not go with it.
    #[test]
    fn printing_a_connection_does_not_print_its_secret() {
        for authentication in
            [Authentication::Machine("s3cret".into()), Authentication::Session("s3cret".into())]
        {
            let said = format!("{:?}", Connection::new("https://board.example/", authentication));
            assert!(!said.contains("s3cret"), "{said}");
            assert!(said.contains("https://board.example"), "{said}");
        }
    }

    #[test]
    fn an_address_is_kept_with_no_slash_at_its_end() {
        let one = Connection::on_this_computer(8091, "x");
        assert_eq!(
            one,
            Connection::new(" http://127.0.0.1:8091/ ", Authentication::Machine("x".into()))
        );
        assert!(!one.authentication.is_a_session());
    }
}
