//! The idea this app takes from the App Context Kit's storage prototype: ONE `(account, app id)` pair names the app's slice
//! of the Storage Kit.
//!
//! ```text
//! partition = PartitionId::for_household("slash-builder/app-context-kit/storage-partition/v2/<account>/<app id>")
//!           = BLAKE3("household:slash-builder/app-context-kit/storage-partition/v2/<account>/<app id>")[0..16]
//! ```
//!
//! * The domain string is fixed and versioned, so the same pair can never collide with a partition another subsystem derives,
//!   and a future change bumps the version instead of silently re-homing everyone's data.
//! * Slashes separate the parts. A validated app id and an account name (checked below) contain none.
//! * The account is in the key: two household members running this app get different partitions; two copies of the app for the
//!   same account share one, which is what lets them sync by content address.
//! * It is not access control: anyone who knows the two strings can compute the partition.
//!
//! The App Context Kit does not hand out an account to the Rust side (the snapshot has none), so the Dart owner passes
//! `ctx.peerAccount`, the same account the peer layer scopes by. That is a gap noted in the README.

use storage_kit::PartitionId;

use crate::error::{Error, Result};

pub const PARTITION_DOMAIN: &str = "slash-builder/app-context-kit/storage-partition/v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Namespace {
    account: String,
    app_id: String,
}

/// A name that is safe to put between separators: 1 to 64 characters, no control characters or `/`.
pub(crate) fn check_label(what: &str, s: &str) -> Result<()> {
    if s.is_empty() || s.chars().count() > 64 || s.chars().any(|c| c.is_control() || c == '/') {
        return Err(Error::Invalid(format!(
            "{what} must be 1 to 64 characters with no control characters or '/'"
        )));
    }
    Ok(())
}

impl Namespace {
    /// `app_id` comes from an accepted snapshot (the Kit's parser already checked its shape); `account` is checked here.
    pub fn new(account: &str, app_id: &str) -> Result<Namespace> {
        check_label("account", account)?;
        Ok(Namespace {
            account: account.to_string(),
            app_id: app_id.to_string(),
        })
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    pub fn subject_id(&self) -> String {
        format!("{PARTITION_DOMAIN}/{}/{}", self.account, self.app_id)
    }

    pub fn partition(&self) -> PartitionId {
        PartitionId::for_household(&self.subject_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_separated() {
        let a = Namespace::new("home", "com.slashbuilder.demo.notes-rust").unwrap();
        assert_eq!(
            a.partition(),
            Namespace::new("home", "com.slashbuilder.demo.notes-rust")
                .unwrap()
                .partition()
        );
        assert_ne!(
            a.partition(),
            Namespace::new("work", "com.slashbuilder.demo.notes-rust")
                .unwrap()
                .partition()
        );
        assert_ne!(
            a.partition(),
            Namespace::new("home", "com.slashbuilder.demo.notepad")
                .unwrap()
                .partition()
        );
        // a prefix of an id is another app, not a sub-namespace
        assert_ne!(
            Namespace::new("home", "com.slashbuilder.demo.notes")
                .unwrap()
                .partition(),
            a.partition()
        );
    }

    /// Pins the derivation for account "00000000-0000-0000-0000-000000000001" and app "com.slashbuilder.demo.notepad", and recomputes it
    /// directly with BLAKE3 so the pin and the code cannot drift together. Changing the domain string or the layout would
    /// re-home every user's data, so it must fail a test.
    #[test]
    fn partition_derivation_is_pinned_and_matches_a_direct_blake3() {
        let a = Namespace::new(
            "00000000-0000-0000-0000-000000000001",
            "com.slashbuilder.demo.notepad",
        )
        .unwrap();
        let s = "household:slash-builder/app-context-kit/storage-partition/v2/00000000-0000-0000-0000-000000000001/com.slashbuilder.demo.notepad";
        let full = storage_kit::Hash::of(s.as_bytes());
        assert_eq!(a.partition().as_bytes(), &full.as_bytes()[..16]);
        assert_eq!(a.partition().to_hex(), full.to_hex()[..32]);
    }

    #[test]
    fn accounts_that_would_break_the_separator_are_refused() {
        for bad in ["", "a\nb", "a/b", "tab\there", &"x".repeat(65)] {
            assert!(
                Namespace::new(bad, "com.slashbuilder.demo.x").is_err(),
                "{bad:?}"
            );
        }
    }
}
