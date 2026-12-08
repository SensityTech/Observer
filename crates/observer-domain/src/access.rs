//! What an account holds on each server: its own permissions and each role's, on the servers each is
//! limited to, or everywhere. At a hub, a list may also name a node's server as `node/server`, or
//! every server of a node as `node/*`.

use crate::permissions::Permissions;

/// What a hub's list names for every server of a node, after the node's id and its slash.
pub const EVERY_SERVER_OF_NODE: &str = "*";

/// How a hub's lists and its relay name a server of one of its nodes.
pub fn node_server(node: &str, server: &str) -> String {
    format!("{node}/{server}")
}

/// The node and the server a hub's list names, when it names a node's.
pub fn split_node_server(entry: &str) -> Option<(&str, &str)> {
    entry.split_once('/')
}

/// What the account's own permissions or one of its roles give, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grant {
    pub permissions: Permissions,
    /// `None` for every server.
    pub servers: Option<Vec<String>>,
}

impl Grant {
    fn holds_on(&self, server: Option<&str>) -> bool {
        match (&self.servers, server) {
            (None, _) => true,
            (Some(servers), Some(server)) => servers.iter().any(|each| names(each, server)),
            (Some(_), None) => false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Access {
    pub is_owner: bool,
    pub own: Grant,
    pub roles: Vec<Grant>,
}

impl Access {
    /// What the account holds on `server`, or everywhere for `None`, which is what Observer's own
    /// routes read: permissions limited to some servers count on theirs alone.
    pub fn on(&self, server: Option<&str>) -> Permissions {
        if self.is_owner {
            return Permissions::all();
        }
        std::iter::once(&self.own)
            .chain(&self.roles)
            .filter(|grant| grant.holds_on(server))
            .fold(Permissions::NONE, |held, grant| held | grant.permissions)
            .closed()
    }
}

/// Whether a list's entry holds on `server`: the same name, or `node/*` for a server of that node.
fn names(entry: &str, server: &str) -> bool {
    if entry == server {
        return true;
    }
    match (split_node_server(entry), split_node_server(server)) {
        (Some((node, EVERY_SERVER_OF_NODE)), Some((of, _))) => node == of,
        _ => false,
    }
}

/// The permissions among `permissions` that only Observer's own routes ask for, which a role or an
/// account limited to some servers may not hold: they would show pages that could not be opened.
pub fn unlimitable(permissions: Permissions) -> Permissions {
    permissions.closed() & Permissions::OBSERVER_ONLY
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::Permissions as P;

    fn limited(permissions: P, servers: &[&str]) -> Grant {
        Grant {
            permissions,
            servers: Some(servers.iter().map(|&server| server.to_owned()).collect()),
        }
    }

    fn everywhere(permissions: P) -> Grant {
        Grant {
            permissions,
            servers: None,
        }
    }

    #[test]
    fn a_limited_role_counts_on_its_servers_alone_and_never_everywhere() {
        let access = Access {
            is_owner: false,
            own: everywhere(P::DASHBOARD_VIEW),
            roles: vec![limited(P::CONSOLE_VIEW, &["test"]), everywhere(P::BANS_VIEW)],
        };

        assert!(
            access
                .on(Some("test"))
                .contains(P::CONSOLE_VIEW | P::BANS_VIEW | P::DASHBOARD_VIEW)
        );
        assert!(!access.on(Some("default")).contains(P::CONSOLE_VIEW));
        assert!(
            access
                .on(Some("default"))
                .contains(P::BANS_VIEW | P::DASHBOARD_VIEW)
        );
        assert!(!access.on(None).contains(P::CONSOLE_VIEW));
        assert!(access.on(None).contains(P::BANS_VIEW));
    }

    #[test]
    fn an_account_limited_to_some_servers_holds_its_own_permissions_there_alone() {
        let access = Access {
            is_owner: false,
            own: limited(P::CONSOLE_WRITE, &["test", "other"]),
            roles: vec![everywhere(P::BANS_VIEW), limited(P::PLAYERS_KICK, &["test"])],
        };

        assert!(
            access
                .on(Some("test"))
                .contains(P::CONSOLE_WRITE | P::CONSOLE_VIEW | P::BANS_VIEW | P::PLAYERS_KICK)
        );
        assert!(access.on(Some("other")).contains(P::CONSOLE_WRITE));
        assert!(!access.on(Some("other")).contains(P::PLAYERS_KICK));
        assert_eq!(access.on(Some("default")), P::BANS_VIEW.closed());
        assert_eq!(access.on(None), P::BANS_VIEW.closed());
    }

    #[test]
    fn an_account_limited_to_no_server_left_holds_its_own_permissions_nowhere() {
        let access = Access {
            is_owner: false,
            own: limited(P::CONSOLE_VIEW, &[]),
            roles: Vec::new(),
        };

        assert_eq!(access.on(Some("default")), P::NONE);
        assert_eq!(access.on(None), P::NONE);
    }

    #[test]
    fn a_hub_s_list_holds_on_one_server_of_a_node_or_on_every_server_of_a_node() {
        let access = Access {
            is_owner: false,
            own: limited(P::CONSOLE_VIEW, &["paris/default"]),
            roles: vec![limited(P::BANS_VIEW, &["lyon/*"]), everywhere(P::DASHBOARD_VIEW)],
        };

        assert!(access.on(Some("paris/default")).contains(P::CONSOLE_VIEW));
        assert!(!access.on(Some("paris/test")).contains(P::CONSOLE_VIEW));
        assert!(!access.on(Some("default")).contains(P::CONSOLE_VIEW));
        assert!(access.on(Some("lyon/default")).contains(P::BANS_VIEW));
        assert!(access.on(Some("lyon/test")).contains(P::BANS_VIEW));
        assert!(!access.on(Some("lyonnais/test")).contains(P::BANS_VIEW));
        assert!(!access.on(Some("paris/default")).contains(P::BANS_VIEW));
        assert!(access.on(Some("paris/test")).contains(P::DASHBOARD_VIEW));
        assert_eq!(access.on(None), P::DASHBOARD_VIEW.closed());
    }

    #[test]
    fn the_owner_holds_everything_everywhere() {
        let owner = Access {
            is_owner: true,
            ..Access::default()
        };

        assert_eq!(owner.on(None), P::all());
        assert_eq!(owner.on(Some("test")), P::all());
    }

    #[test]
    fn managing_accounts_reading_the_audit_and_sftp_are_never_limited() {
        assert_eq!(unlimitable(P::CONSOLE_VIEW | P::PLAYERS_KICK), P::NONE);
        assert_eq!(
            unlimitable(P::USERS_MANAGE | P::AUDIT_VIEW | P::FILES_MANAGE | P::CONSOLE_VIEW),
            P::USERS_MANAGE | P::AUDIT_VIEW | P::FILES_MANAGE
        );
    }
}
