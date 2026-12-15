//! SPA-side domain model of the Organizations demo scenario.
//!
//! These types serve the mock-only UI. They are **not** the backend contract: the
//! Protobuf/ConnectRPC types will be mapped to them by an adapter behind the API
//! port once `OrganizationService` is stabilized. Everything here is pure.

/// Opaque organization identifier taken from the URL.
///
/// The backend id format is not fixed yet, so the SPA only guarantees that the
/// value is a non-empty segment of URL-unreserved characters. Such a segment
/// never needs percent-encoding, which keeps `parse`/`to_path` an exact round trip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrganizationId(String);

impl OrganizationId {
    pub fn parse(raw: &str) -> Option<Self> {
        let is_unreserved =
            |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~');
        (!raw.is_empty() && raw.chars().all(is_unreserved)).then(|| Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Organization kind. Names follow the current draft of the organization contract,
/// but the SPA owns this enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganizationKind {
    Company,
    SoleProprietor,
}

impl OrganizationKind {
    pub const ALL: [Self; 2] = [Self::Company, Self::SoleProprietor];

    /// Stable key used for `<option value>`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Company => "company",
            Self::SoleProprietor => "sole-proprietor",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

/// Mock-only: the current contract draft has no organization status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrganizationStatus {
    Active,
    Suspended,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Organization {
    pub id: OrganizationId,
    pub display_name: String,
    pub kind: OrganizationKind,
    pub status: OrganizationStatus,
    pub registration_number: Option<String>,
    /// Seconds since the Unix epoch (UTC).
    pub created_at: i64,
    /// Mock-only owner description (no real personal data).
    pub owner_name: String,
}

/// A form that passed local validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewOrganization {
    pub display_name: String,
    pub kind: OrganizationKind,
    pub registration_number: Option<String>,
}

// --- local form validation -------------------------------------------------------
//
// Only obvious constraints are checked here. Business rules and the final
// validation stay on the server, which remains the source of truth.

pub const NAME_MAX_CHARS: usize = 120;
pub const REGISTRATION_MAX_CHARS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindError {
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationError {
    TooLong,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormErrors {
    pub name: Option<NameError>,
    pub kind: Option<KindError>,
    pub registration: Option<RegistrationError>,
}

pub fn validate(
    name: &str,
    kind: Option<OrganizationKind>,
    registration: &str,
) -> Result<NewOrganization, FormErrors> {
    let name = name.trim();
    let registration = registration.trim();

    let mut errors = FormErrors::default();
    if name.is_empty() {
        errors.name = Some(NameError::Empty);
    } else if name.chars().count() > NAME_MAX_CHARS {
        errors.name = Some(NameError::TooLong);
    }
    if kind.is_none() {
        errors.kind = Some(KindError::Missing);
    }
    if registration.chars().count() > REGISTRATION_MAX_CHARS {
        errors.registration = Some(RegistrationError::TooLong);
    }

    match (kind, errors == FormErrors::default()) {
        (Some(kind), true) => Ok(NewOrganization {
            display_name: name.to_owned(),
            kind,
            registration_number: (!registration.is_empty()).then(|| registration.to_owned()),
        }),
        _ => Err(errors),
    }
}

// --- pure selectors --------------------------------------------------------------

/// Local search and filter for the list screen; newest organizations first.
pub fn filter_organizations(
    organizations: &[Organization],
    query: &str,
    active_only: bool,
) -> Vec<Organization> {
    let query = query.trim().to_lowercase();
    let mut result: Vec<Organization> = organizations
        .iter()
        .filter(|org| !active_only || org.status == OrganizationStatus::Active)
        .filter(|org| {
            query.is_empty()
                || org.display_name.to_lowercase().contains(&query)
                || org
                    .registration_number
                    .as_deref()
                    .is_some_and(|number| number.to_lowercase().contains(&query))
        })
        .cloned()
        .collect();
    result.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| a.display_name.cmp(&b.display_name))
    });
    result
}

/// `DD.MM.YYYY` in UTC for a Unix timestamp.
pub fn format_date(unix_seconds: i64) -> String {
    // Civil-from-days (H. Hinnant), valid for the whole proleptic Gregorian calendar.
    let z = unix_seconds.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{day:02}.{month:02}.{year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn org(
        name: &str,
        status: OrganizationStatus,
        created_at: i64,
        number: Option<&str>,
    ) -> Organization {
        Organization {
            id: OrganizationId::parse("org-1").unwrap(),
            display_name: name.to_owned(),
            kind: OrganizationKind::Company,
            status,
            registration_number: number.map(str::to_owned),
            created_at,
            owner_name: "Owner".to_owned(),
        }
    }

    #[test]
    fn format_date_known_values() {
        assert_eq!(format_date(0), "01.01.1970");
        assert_eq!(format_date(951_782_400), "29.02.2000");
        assert_eq!(format_date(1_767_225_600), "01.01.2026");
        assert_eq!(format_date(1_767_225_599), "31.12.2025");
        assert_eq!(format_date(-1), "31.12.1969");
    }

    #[test]
    fn kind_key_round_trip() {
        for kind in OrganizationKind::ALL {
            assert_eq!(OrganizationKind::from_key(kind.key()), Some(kind));
        }
        assert_eq!(OrganizationKind::from_key(""), None);
        assert_eq!(OrganizationKind::from_key("nope"), None);
    }

    #[test]
    fn validate_accepts_and_normalizes() {
        let ok = validate("  Дом  ", Some(OrganizationKind::Company), "  ").unwrap();
        assert_eq!(ok.display_name, "Дом");
        assert_eq!(ok.registration_number, None);

        let ok = validate("Дом", Some(OrganizationKind::SoleProprietor), " 42 ").unwrap();
        assert_eq!(ok.registration_number.as_deref(), Some("42"));
    }

    #[test]
    fn validate_reports_every_problem_at_once() {
        let errors = validate("   ", None, &"1".repeat(REGISTRATION_MAX_CHARS + 1)).unwrap_err();
        assert_eq!(errors.name, Some(NameError::Empty));
        assert_eq!(errors.kind, Some(KindError::Missing));
        assert_eq!(errors.registration, Some(RegistrationError::TooLong));
    }

    #[test]
    fn validate_length_counts_chars_not_bytes() {
        let name = "я".repeat(NAME_MAX_CHARS);
        assert!(validate(&name, Some(OrganizationKind::Company), "").is_ok());
        let name = "я".repeat(NAME_MAX_CHARS + 1);
        assert_eq!(
            validate(&name, Some(OrganizationKind::Company), "")
                .unwrap_err()
                .name,
            Some(NameError::TooLong)
        );
    }

    #[test]
    fn filter_matches_name_and_number_case_insensitively() {
        let all = [
            org("Демо Дом", OrganizationStatus::Active, 1, Some("AB-1")),
            org("Другая", OrganizationStatus::Active, 2, None),
        ];
        assert_eq!(filter_organizations(&all, "дом", false).len(), 1);
        assert_eq!(filter_organizations(&all, "ab-1", false).len(), 1);
        assert_eq!(filter_organizations(&all, "  ", false).len(), 2);
        assert!(filter_organizations(&all, "zzz", false).is_empty());
    }

    #[test]
    fn filter_active_only_and_newest_first() {
        let all = [
            org("Старая", OrganizationStatus::Active, 1, None),
            org("Новая", OrganizationStatus::Active, 3, None),
            org("Пауза", OrganizationStatus::Suspended, 2, None),
        ];
        let names =
            |v: Vec<Organization>| v.into_iter().map(|o| o.display_name).collect::<Vec<_>>();
        assert_eq!(
            names(filter_organizations(&all, "", false)),
            ["Новая", "Пауза", "Старая"]
        );
        assert_eq!(
            names(filter_organizations(&all, "", true)),
            ["Новая", "Старая"]
        );
    }
}
