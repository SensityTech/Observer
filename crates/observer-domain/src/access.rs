//! What an account holds on each server: its own permissions everywhere, and each role's on the
//! servers the role is limited to, or everywhere.

use crate::permissions::Permissions;

/// What one role gives, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub own: Permissions,
    pub roles: Vec<Grant>,
}

impl Access {
    /// What the account holds on `server`, or everywhere for `None`, which is what Observer's own
    /// routes read: a role limited to some servers counts on theirs alone.
    pub fn on(&self, server: Option<&str>) -> Permissions {
        if self.is_owner {
            return Permissions::all();
        }
        self.roles
            .iter()
            .filter(|grant| grant.holds_on(server))
            .fold(self.own, |held, grant| held | grant.permissions)
            .closed()
    }
}

/// The permissions among `permissions` that only Observer's own routes ask for, which a role
/// limited to some servers may not give: they would show pages its holders could not open.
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

    #[test]
    fn a_limited_role_counts_on_its_servers_alone_and_never_everywhere() {
        let access = Access {
            is_owner: false,
            own: P::DASHBOARD_VIEW,
            roles: vec![
                limited(P::CONSOLE_VIEW, &["test"]),
                Grant {
                    permissions: P::BANS_VIEW,
                    servers: None,
                },
            ],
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
