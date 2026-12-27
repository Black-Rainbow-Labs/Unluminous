//! What a host's web views may load, keep on the disk and run.
//!
//! Two kinds of host are built on this crate. A browser reaches the web and keeps cookies, which is
//! [`WebOptions::browser`]. A media player shows one page the application wrote and plays bytes the application
//! hands it, and must reach nothing else and keep nothing, which is [`WebOptions::media`].

use std::sync::Arc;

use crate::browser::{canonical_in, engine_url_in, own_scheme, BLANK};
use crate::media::Protocol;

/// What a host's views may load, keep and run. Fixed when the host is made.
#[derive(Clone)]
pub struct WebOptions {
    /// The schemes a page may be navigated to. Anything else is refused before a request is made.
    pub allowed_schemes: Vec<String>,
    /// Whether the empty page a new tab starts on may be shown.
    pub allows_blank: bool,
    /// The application's own protocols: a scheme, and what answers a request to it.
    pub protocols: Vec<(String, Arc<dyn Protocol>)>,
    /// Whether HTML files are served under the application's own scheme, each tab rooted at its folder.
    pub serves_local_pages: bool,
    /// Whether session cookies are kept beside the profile and given back to the next run's pages.
    pub session_cookies: bool,
    /// Whether pages are given the link and zoom scripts and the clipboard, which a browser's are.
    pub page_scripts: bool,
    /// Whether the engine keeps its profile in memory: no cache, history or cookies written.
    pub private: bool,
    /// Whether the engine is refused every name lookup, so nothing a page asks for reaches the network.
    pub offline: bool,
    /// Whether a view is refused until [`crate::browser::BrowserHost::set_profile`] has named a folder.
    pub needs_a_folder: bool,
}

impl WebOptions {
    /// A browser's pages: the web, local HTML files, cookies and a cache in the profile folder.
    pub fn browser() -> Self {
        Self {
            allowed_schemes: vec!["http".to_owned(), "https".to_owned(), own_scheme().to_owned()],
            allows_blank: true,
            protocols: Vec::new(),
            serves_local_pages: true,
            session_cookies: true,
            page_scripts: true,
            private: false,
            offline: false,
            needs_a_folder: false,
        }
    }

    /// A media player's one page, served by `protocol` under `scheme`: nothing else may be navigated to, no name
    /// is looked up, the engine's profile is in memory, and its folder has to be named.
    /// @param scheme - the scheme the page and its media are under, such as `irr`
    /// @param protocol - what answers a request to it
    pub fn media(scheme: &str, protocol: Arc<dyn Protocol>) -> Self {
        Self {
            allowed_schemes: vec![scheme.to_owned()],
            allows_blank: false,
            protocols: vec![(scheme.to_owned(), protocol)],
            serves_local_pages: false,
            session_cookies: false,
            page_scripts: false,
            private: true,
            offline: true,
            needs_a_folder: true,
        }
    }

    /// Whether a page may go to `url`, in the form the engine reports it.
    ///
    /// WebView2 has no scheme of an application's own, so `irr://media/1` is reported as `http://irr.media/1`.
    /// That form is read back into the scheme it stands for, and is the only `http` address allowed when `http`
    /// itself is not.
    /// @param url - the address a page is about to go to
    pub fn allows(&self, url: &str) -> bool {
        if url == BLANK {
            return self.allows_blank;
        }
        let served = self
            .served_schemes()
            .find(|scheme| canonical_in(url, scheme).starts_with(&format!("{scheme}://")));
        let scheme = match served {
            Some(scheme) => scheme.to_owned(),
            None => match url::Url::parse(url) {
                Ok(parsed) => parsed.scheme().to_owned(),
                Err(_) => return false,
            },
        };
        self.allowed_schemes.contains(&scheme)
    }

    /// The address to hand the engine for `url`. See [`crate::browser`]'s note on WebView2's schemes.
    pub(crate) fn engine_url(&self, url: &str) -> String {
        self.served_schemes().fold(url.to_owned(), |url, scheme| engine_url_in(&url, scheme))
    }

    /// Every scheme a custom protocol answers here.
    fn served_schemes(&self) -> impl Iterator<Item = &str> {
        let own = self.serves_local_pages.then(own_scheme);
        self.protocols.iter().map(|(scheme, _)| scheme.as_str()).chain(own)
    }

    /// The arguments WebView2 is started with, or `None` for wry's own.
    ///
    /// Giving any replaces wry's, so its own are repeated here. `--host-resolver-rules` fails every name and
    /// every address, which leaves a page nothing on the network to reach; a custom protocol is answered before a
    /// name is looked up, so it still works.
    pub(crate) fn browser_arguments(&self) -> Option<String> {
        self.offline.then(|| {
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
             --autoplay-policy=no-user-gesture-required --disable-background-networking \
             --disable-component-update --host-resolver-rules=\"MAP * ~NOTFOUND\""
                .to_owned()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::ResourceReply;

    struct Nothing;

    impl Protocol for Nothing {
        fn answer(&self, _method: &str, _uri: &str, _range: Option<&str>) -> ResourceReply {
            ResourceReply::empty(404)
        }
    }

    #[test]
    fn a_player_may_go_to_its_own_scheme_in_either_form_and_nowhere_else() {
        let options = WebOptions::media("irr", Arc::new(Nothing));
        for allowed in ["irr://media/1", "http://irr.media/1/player", "irr://media/1#t=3"] {
            assert!(options.allows(allowed), "{allowed}");
        }
        for refused in [
            "https://example.com/",
            "http://example.com/",
            "http://irrigation.example/",
            "http://example.com/irr.media",
            "about:blank",
            "file:///C:/secret.txt",
            "data:text/html,hello",
            "javascript:alert(1)",
            "unluminous://tab-1/index.html",
            "",
        ] {
            assert!(!options.allows(refused), "{refused}");
        }
    }

    #[test]
    fn a_browser_goes_to_the_web_and_to_its_own_pages() {
        let options = WebOptions::browser();
        for allowed in
            ["https://example.com/", "http://unluminous.tab-1/a.html", "unluminous://tab-1/", BLANK]
        {
            assert!(options.allows(allowed), "{allowed}");
        }
        assert!(!options.allows("file:///C:/secret.txt"));
        assert!(options.browser_arguments().is_none(), "a browser is started as it always was");
    }
}
