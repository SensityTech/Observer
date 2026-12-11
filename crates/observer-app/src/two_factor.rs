//! Two-factor authentication for accounts with a password: RFC 6238 codes from an authenticator
//! app, which `totp-rs` computes, one-time recovery codes, and the owner's requirement. Accounts
//! that sign in with Discord are never asked: Discord checks who they are.

use std::fmt::Write as _;

use jiff::Timestamp;
use observer_domain::accounts::{QrCode, RecoveryCodes, TwoFactorSettings, TwoFactorSetup, TwoFactorStatus};
use observer_domain::audit::{ActorKind, AuditAction};
use observer_domain::backups::Secret;
use observer_domain::error::ErrorCode;
use observer_store::{Connection, sessions, two_factor, users};
use qrcodegen::QrCodeEcc;
use serde_json::json;
use totp_rs::{Algorithm, Builder, Totp};

use crate::accounts::{Accounts, existing};
use crate::audit::Record;
use crate::users::lift_locks;
use crate::{Caller, Error, secrets};

const ISSUER: &str = "Observer";
/// 160 bits, as RFC 4226 recommends.
const KEY_BYTES: usize = 20;
const RECOVERY_CODES: usize = 10;
/// Ten symbols of Crockford's base32, 50 bits, written as two groups of five.
const RECOVERY_SYMBOLS: usize = 10;
/// No `i`, `l`, `o` or `u`: a recovery code is read off paper and typed by hand.
const RECOVERY_ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// How a code typed at a sign-in or a confirmation was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Redeemed {
    /// The authenticator app's code, for a 30-second step no later code may reuse.
    App,
    /// One of the account's recovery codes, used up; this many are left.
    Recovery { left: u32 },
}

impl Redeemed {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Recovery { .. } => "recoveryCode",
        }
    }
}

/// Checks `code` against the account's second factor and uses it up. `None` for a wrong code, an
/// app's code already used, or an account without two-factor authentication on.
pub(crate) fn redeem(
    conn: &Connection,
    user_id: i64,
    code: &str,
    now: Timestamp,
) -> Result<Option<Redeemed>, Error> {
    let Some(row) = two_factor::get(conn, user_id)? else {
        return Ok(None);
    };
    if row.enabled_at.is_none() {
        return Ok(None);
    }
    if let Some(digits) = app_code(code) {
        let Some(step) = step_of(&row.secret, &digits, now)? else {
            return Ok(None);
        };
        return Ok(two_factor::take_step(conn, user_id, step)?.then_some(Redeemed::App));
    }
    let Some(recovery) = recovery_code(code) else {
        return Ok(None);
    };
    if !two_factor::use_recovery_code(conn, user_id, &secrets::sha256(recovery.as_bytes()))? {
        return Ok(None);
    }
    let left = two_factor::recovery_codes_left(conn, user_id)?;
    Ok(Some(Redeemed::Recovery { left }))
}

/// Six digits, spaces between them allowed, as apps show them.
fn app_code(code: &str) -> Option<String> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    (digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(digits)
}

/// A recovery code whatever its case, dashes and spaces.
fn recovery_code(code: &str) -> Option<String> {
    let symbols: String = code
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_lowercase())
        .collect();
    (symbols.len() == RECOVERY_SYMBOLS && symbols.bytes().all(|byte| RECOVERY_ALPHABET.contains(&byte)))
        .then_some(symbols)
}

/// The step `code` is the app's code for, one step either side of now allowed for a clock that
/// drifts.
fn step_of(secret: &Secret, code: &str, now: Timestamp) -> Result<Option<i64>, Error> {
    let totp = totp(secret, None)?;
    let Ok(seconds) = u64::try_from(now.as_second()) else {
        return Ok(None);
    };
    Ok(totp
        .check(code, seconds)
        .and_then(|step| i64::try_from(step).ok()))
}

fn totp(secret: &Secret, account: Option<&str>) -> Result<Totp, Error> {
    let key = secrets::from_base32(secret.expose()).ok_or(ErrorCode::Internal)?;
    let builder = Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(1)
        .with_step_duration(30)
        .with_secret(key);
    let builder = match account {
        Some(account) => builder.with_issuer(Some(ISSUER)).with_account_name(account),
        None => builder,
    };
    builder.build().map_err(|_| ErrorCode::Internal.into())
}

fn new_recovery_codes() -> Result<(Vec<String>, Vec<[u8; 32]>), Error> {
    let mut codes = Vec::with_capacity(RECOVERY_CODES);
    while codes.len() < RECOVERY_CODES {
        let symbols: String = secrets::random::<RECOVERY_SYMBOLS>()?
            .iter()
            .map(|byte| char::from(RECOVERY_ALPHABET[usize::from(byte & 31)]))
            .collect();
        if !codes.contains(&symbols) {
            codes.push(symbols);
        }
    }
    let hashes = codes
        .iter()
        .map(|code| secrets::sha256(code.as_bytes()))
        .collect();
    let shown = codes
        .iter()
        .map(|code| format!("{}-{}", &code[..5], &code[5..]))
        .collect();
    Ok((shown, hashes))
}

/// The QR code's dark modules as one SVG path, a unit square each.
fn qr_code(text: &str) -> Result<QrCode, Error> {
    let qr = qrcodegen::QrCode::encode_text(text, QrCodeEcc::Medium).map_err(|_| ErrorCode::Internal)?;
    let size = qr.size();
    let mut path = String::new();
    for y in 0..size {
        let mut x = 0;
        while x < size {
            if !qr.get_module(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < size && qr.get_module(x, y) {
                x += 1;
            }
            let run = x - start;
            let _ = write!(path, "M{start} {y}h{run}v1h-{run}z");
        }
    }
    Ok(QrCode {
        size: u32::try_from(size).unwrap_or_default(),
        path,
    })
}

impl Accounts {
    pub async fn two_factor_status(&self, caller: &Caller) -> Result<TwoFactorStatus, Error> {
        let user_id = caller.user_id;
        self.db
            .read(move |conn| -> Result<_, Error> {
                let user = existing(conn, user_id)?;
                let row = two_factor::get(conn, user_id)?;
                Ok(TwoFactorStatus {
                    enabled: user.two_factor,
                    enabled_at: row.and_then(|row| row.enabled_at),
                    required: user.two_factor_required,
                    recovery_codes_left: two_factor::recovery_codes_left(conn, user_id)?,
                })
            })
            .await
    }

    /// Draws a new key for the caller's authenticator app. Nothing is on until a first code
    /// confirms it; a key drawn before and never confirmed is replaced.
    pub async fn start_two_factor(&self, caller: &Caller, password: String) -> Result<TwoFactorSetup, Error> {
        refuse_two_factor_change(caller)?;
        self.confirm_password(caller, password, AuditAction::TwoFactorEnabled)
            .await?;
        let secret = Secret::new(secrets::base32(&secrets::random::<KEY_BYTES>()?));
        let uri = totp(&secret, Some(&caller.username))?
            .to_url()
            .map_err(|_| ErrorCode::Internal)?;
        let qr = qr_code(&uri)?;
        let (user_id, now) = (caller.user_id, self.clock.now());
        let stored = secret.clone();
        let started = self
            .db
            .write(move |tx| two_factor::start(tx, user_id, &stored, now))
            .await?;
        if !started {
            return Err(ErrorCode::TwoFactorAlreadyEnabled.into());
        }
        Ok(TwoFactorSetup {
            secret: secret.expose().to_owned(),
            uri,
            qr,
        })
    }

    /// Turns on the key the caller's app shows `code` for, and makes the recovery codes, shown
    /// once.
    pub async fn confirm_two_factor(&self, caller: &Caller, code: &str) -> Result<RecoveryCodes, Error> {
        refuse_two_factor_change(caller)?;
        let digits = app_code(code).ok_or(ErrorCode::InvalidTwoFactorCode)?;
        let (codes, hashes) = new_recovery_codes()?;
        let record = Record::by(caller, AuditAction::TwoFactorEnabled).target(&caller.username);
        let (user_id, now) = (caller.user_id, self.clock.now());
        self.db
            .write(move |tx| -> Result<_, Error> {
                let row = two_factor::get(tx, user_id)?.ok_or(ErrorCode::TwoFactorNotEnabled)?;
                if row.enabled_at.is_some() {
                    return Err(ErrorCode::TwoFactorAlreadyEnabled.into());
                }
                let step = step_of(&row.secret, &digits, now)?.ok_or(ErrorCode::InvalidTwoFactorCode)?;
                two_factor::enable(tx, user_id, step, now)?;
                two_factor::set_recovery_codes(tx, user_id, &hashes)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(RecoveryCodes { codes })
    }

    /// New recovery codes in place of the old ones, shown once. They take the password and a code:
    /// the password alone would make codes that stand for the phone.
    pub async fn regenerate_recovery_codes(
        &self,
        caller: &Caller,
        password: String,
        code: &str,
    ) -> Result<RecoveryCodes, Error> {
        let user_id = caller.user_id;
        if !self
            .db
            .read(move |conn| existing(conn, user_id))
            .await?
            .two_factor
        {
            return Err(ErrorCode::TwoFactorNotEnabled.into());
        }
        self.confirm_password(caller, password, AuditAction::RecoveryCodesRegenerated)
            .await?;
        let (codes, hashes) = new_recovery_codes()?;
        let record = Record::by(caller, AuditAction::RecoveryCodesRegenerated).target(&caller.username);
        let now = self.clock.now();
        self.with_second_factor(
            caller,
            code,
            AuditAction::RecoveryCodesRegenerated,
            move |tx, _| {
                two_factor::set_recovery_codes(tx, user_id, &hashes)?;
                record.write(tx, now)?;
                Ok(())
            },
        )
        .await?;
        Ok(RecoveryCodes { codes })
    }

    /// Turns the caller's two-factor authentication off, unless the owner asks for it. It takes the
    /// password and a code, as new recovery codes do.
    pub async fn disable_two_factor(
        &self,
        caller: &Caller,
        password: String,
        code: &str,
    ) -> Result<(), Error> {
        let user_id = caller.user_id;
        let user = self.db.read(move |conn| existing(conn, user_id)).await?;
        if !user.two_factor {
            return Err(ErrorCode::TwoFactorNotEnabled.into());
        }
        if user.two_factor_required {
            return Err(ErrorCode::TwoFactorEnforced.into());
        }
        self.confirm_password(caller, password, AuditAction::TwoFactorDisabled)
            .await?;
        let record = Record::by(caller, AuditAction::TwoFactorDisabled).target(&caller.username);
        let now = self.clock.now();
        self.with_second_factor(caller, code, AuditAction::TwoFactorDisabled, move |tx, _| {
            if !two_factor::delete(tx, user_id)? {
                return Err(ErrorCode::TwoFactorNotEnabled.into());
            }
            record.write(tx, now)?;
            Ok(())
        })
        .await?;
        self.sessions_changed();
        Ok(())
    }

    /// Runs `change` in the transaction that uses up `code`, the caller's app code or one of their
    /// recovery codes. A wrong code changes nothing, and counts toward the caller's locks as a
    /// wrong password does, audited as a failed `attempted`.
    pub(crate) async fn with_second_factor<T, F>(
        &self,
        caller: &Caller,
        code: &str,
        attempted: AuditAction,
        change: F,
    ) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&Connection, Redeemed) -> Result<T, Error> + Send + 'static,
    {
        let attempt = self.attempts.reserve(caller.client.ip, true)?;
        let used = Record::by(caller, AuditAction::RecoveryCodeUsed).target(&caller.username);
        let (user_id, code, now) = (caller.user_id, code.to_owned(), self.clock.now());
        let changed = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let Some(redeemed) = redeem(tx, user_id, &code, now)? else {
                    return Ok(None);
                };
                if let Redeemed::Recovery { left } = redeemed {
                    used.details(json!({ "left": left })).write(tx, now)?;
                }
                change(tx, redeemed).map(Some)
            })
            .await?;
        let Some(changed) = changed else {
            self.record_confirmation_failure(caller, attempted).await?;
            return Err(ErrorCode::InvalidTwoFactorCode.into());
        };
        attempt.succeeded();
        Ok(changed)
    }

    /// `observer user reset-two-factor`: for an account whose phone is lost. Its sessions end and its
    /// login locks go; it signs in with its password alone, and sets two-factor authentication up
    /// again when the owner asks for it. Returns whether it was on.
    pub async fn reset_two_factor_from_cli(&self, username: &str) -> Result<bool, Error> {
        let username = username.to_owned();
        let now = self.clock.now();
        let reset = self
            .db
            .write(move |tx| -> Result<_, Error> {
                let mut user = users::find(tx, &username)?.ok_or(ErrorCode::NotFound)?;
                if !two_factor::delete(tx, user.id)? {
                    return Ok(false);
                }
                user.auth_epoch += 1;
                user.version += 1;
                users::update(tx, &user)?;
                sessions::delete_for_user(tx, user.id, None)?;
                lift_locks(tx, &user.username, now)?;
                Record::operator(ActorKind::Cli, AuditAction::TwoFactorReset)
                    .target(&user.username)
                    .details(json!({ "userId": user.id }))
                    .write(tx, now)?;
                Ok(true)
            })
            .await?;
        if reset {
            self.sessions_changed();
        }
        Ok(reset)
    }

    pub async fn two_factor_settings(&self) -> Result<TwoFactorSettings, Error> {
        let required = self
            .db
            .read(|conn| Ok::<_, Error>(two_factor::required(conn)?))
            .await?;
        Ok(TwoFactorSettings { required })
    }

    /// Asks every account for two-factor authentication, or stops asking: its own, or Discord's for
    /// an account that signs in with Discord. The owner turns theirs on first: asking it of everyone
    /// would otherwise stop them at their next page.
    pub async fn set_two_factor_settings(
        &self,
        caller: &Caller,
        settings: TwoFactorSettings,
    ) -> Result<(), Error> {
        let record = Record::by(caller, AuditAction::TwoFactorRequirementChanged)
            .details(json!({ "required": settings.required }));
        let (user_id, now) = (caller.user_id, self.clock.now());
        self.db
            .write(move |tx| -> Result<_, Error> {
                if settings.required && !existing(tx, user_id)?.two_factor {
                    return Err(ErrorCode::TwoFactorNotEnabled.into());
                }
                if two_factor::required(tx)? == settings.required {
                    return Ok(());
                }
                two_factor::set_required(tx, settings.required)?;
                record.write(tx, now)?;
                Ok(())
            })
            .await?;
        self.sessions_changed();
        Ok(())
    }
}

fn refuse_two_factor_change(caller: &Caller) -> Result<(), Error> {
    if caller.discord {
        return Err(ErrorCode::DiscordAccount.into());
    }
    if caller.must_change_password {
        return Err(ErrorCode::PasswordChangeRequired.into());
    }
    Ok(())
}

/// The code an authenticator app shows for `secret`, in base32, at `now`.
#[cfg(any(test, feature = "test-support"))]
pub fn code_at(secret: &str, now: Timestamp) -> String {
    let seconds = u64::try_from(now.as_second()).unwrap_or_default();
    totp(&Secret::new(secret), None)
        .map(|totp| totp.generate(seconds).to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rfc_6238_sha1_vectors_come_out_of_the_key_as_stored() {
        // RFC 6238, appendix B: the key "12345678901234567890", eight digits there, six here.
        let secret = secrets::base32(b"12345678901234567890");
        for (seconds, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (2_000_000_000, "279037"),
        ] {
            assert_eq!(code_at(&secret, Timestamp::from_second(seconds).unwrap()), code);
        }
    }

    #[test]
    fn a_code_is_taken_one_step_either_side_of_now_and_no_further() {
        let secret = Secret::new(secrets::base32(b"12345678901234567890"));
        let now = Timestamp::from_second(1_111_111_109).unwrap();
        let step = 1_111_111_109 / 30;
        for (offset, taken) in [(-60, false), (-30, true), (0, true), (30, true), (60, false)] {
            let code = code_at(
                secret.expose(),
                Timestamp::from_second(1_111_111_109 + offset).unwrap(),
            );
            let expected = taken.then_some(step + offset / 30);
            assert_eq!(step_of(&secret, &code, now).unwrap(), expected, "{offset}");
        }
    }

    #[test]
    fn codes_are_read_as_typed() {
        assert_eq!(app_code(" 123 456 "), Some("123456".to_owned()));
        assert_eq!(app_code("12345"), None);
        assert_eq!(app_code("12345a"), None);
        assert_eq!(recovery_code("ABCDE-FGH23"), Some("abcdefgh23".to_owned()));
        assert_eq!(recovery_code("abcde fgh23"), Some("abcdefgh23".to_owned()));
        assert_eq!(recovery_code("abcde-fghi3"), None);
        assert_eq!(recovery_code("abcde-fgh2"), None);
    }

    #[test]
    fn recovery_codes_are_ten_distinct_codes_whose_hashes_match_what_is_typed() {
        let (codes, hashes) = new_recovery_codes().unwrap();
        assert_eq!(codes.len(), RECOVERY_CODES);
        let mut distinct = codes.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), RECOVERY_CODES);
        for (code, hash) in codes.iter().zip(&hashes) {
            assert_eq!(code.len(), 11);
            assert_eq!(&code[5..6], "-");
            let typed = recovery_code(&code.to_uppercase()).unwrap();
            assert_eq!(&secrets::sha256(typed.as_bytes()), hash);
        }
    }

    #[test]
    fn the_qr_code_is_square_and_draws_unit_rows() {
        let qr =
            qr_code("otpauth://totp/Observer:ada?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&issuer=Observer")
                .unwrap();
        assert!(qr.size >= 21);
        assert!(qr.path.starts_with("M0 0h7v1h-7z"));
    }
}
