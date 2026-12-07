//! What an account holds on each server: its own permissions and each role's, on the servers each is
//! limited to, or everywhere.

use crate::permissions::Permissions;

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
            (Some(servers), Some(server)) => servers.iter().any(|each| each == server),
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
