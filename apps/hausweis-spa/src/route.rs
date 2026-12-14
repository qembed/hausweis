//! Pure URL ↔ route model.
//!
//! No I/O, no global state: `parse` and `to_path` are total functions and the
//! only things the router layer is allowed to rely on.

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Route {
    #[default]
    Home,
    Dashboard,
    Organizations,
    CreateOrganization,
    Organization(OrganizationId),
    Profile,
    Settings,
    NotFound,
}

/// Top-level navigation section; several routes may belong to one section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Home,
    Dashboard,
    Organizations,
    Profile,
    Settings,
}

impl Section {
    pub const ALL: [Self; 5] = [
        Self::Home,
        Self::Dashboard,
        Self::Organizations,
        Self::Profile,
        Self::Settings,
    ];

    /// The landing route of the section.
    pub fn route(self) -> Route {
        match self {
            Self::Home => Route::Home,
            Self::Dashboard => Route::Dashboard,
            Self::Organizations => Route::Organizations,
            Self::Profile => Route::Profile,
            Self::Settings => Route::Settings,
        }
    }
}

/// Extracts the path (with query and fragment) from an absolute or relative URL.
fn path_of(href: &str) -> &str {
    match href.split_once("://") {
        Some((scheme, rest)) if !scheme.contains(['/', '?', '#']) => rest
            .find(['/', '?', '#'])
            .map(|i| &rest[i..])
            .filter(|tail| tail.starts_with('/'))
            .unwrap_or("/"),
        _ => href,
    }
}

impl Route {
    /// Parses a full `location.href` (what `dominator::routing::url()` yields).
    pub fn from_href(href: &str) -> Self {
        Self::parse(path_of(href))
    }

    /// The navigation section this route belongs to; `None` for `NotFound`.
    pub fn section(&self) -> Option<Section> {
        match self {
            Self::Home => Some(Section::Home),
            Self::Dashboard => Some(Section::Dashboard),
            Self::Organizations | Self::CreateOrganization | Self::Organization(_) => {
                Some(Section::Organizations)
            }
            Self::Profile => Some(Section::Profile),
            Self::Settings => Some(Section::Settings),
            Self::NotFound => None,
        }
    }

    /// Parses the path component of a URL. Query and fragment are ignored;
    /// a single trailing slash is tolerated; anything unknown is `NotFound`.
    pub fn parse(url: &str) -> Self {
        let path = url.split(['?', '#']).next().unwrap_or_default();

        let Some(rest) = path.strip_prefix('/') else {
            return Self::NotFound;
        };
        // "" is the root; otherwise at most one trailing slash is dropped, so
        // "//" and "/a//" leave an empty segment that matches nothing.
        let segments: Vec<&str> = match rest {
            "" => Vec::new(),
            _ => rest.strip_suffix('/').unwrap_or(rest).split('/').collect(),
        };

        match segments.as_slice() {
            [] => Self::Home,
            ["dashboard"] => Self::Dashboard,
            ["organizations"] => Self::Organizations,
            ["organizations", "new"] => Self::CreateOrganization,
            ["organizations", id] => {
                OrganizationId::parse(id).map_or(Self::NotFound, Self::Organization)
            }
            ["profile"] => Self::Profile,
            ["settings"] => Self::Settings,
            _ => Self::NotFound,
        }
    }

    pub fn to_path(&self) -> String {
        match self {
            Self::Home => "/".to_owned(),
            Self::Dashboard => "/dashboard".to_owned(),
            Self::Organizations => "/organizations".to_owned(),
            Self::CreateOrganization => "/organizations/new".to_owned(),
            Self::Organization(id) => format!("/organizations/{}", id.as_str()),
            Self::Profile => "/profile".to_owned(),
            Self::Settings => "/settings".to_owned(),
            Self::NotFound => "/404".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn org(id: &str) -> Route {
        Route::Organization(OrganizationId::parse(id).expect("valid test id"))
    }

    fn all_routes() -> Vec<Route> {
        vec![
            Route::Home,
            Route::Dashboard,
            Route::Organizations,
            Route::CreateOrganization,
            org("42"),
            org("org_01.A-b~c"),
            Route::Profile,
            Route::Settings,
            Route::NotFound,
        ]
    }

    #[test]
    fn round_trip_is_stable_for_every_route() {
        for route in all_routes() {
            assert_eq!(
                Route::parse(&route.to_path()),
                route,
                "path: {}",
                route.to_path()
            );
        }
    }

    #[test]
    fn parses_supported_paths() {
        let cases = [
            ("/", Route::Home),
            ("/dashboard", Route::Dashboard),
            ("/organizations", Route::Organizations),
            ("/organizations/new", Route::CreateOrganization),
            ("/organizations/abc-123", org("abc-123")),
            ("/profile", Route::Profile),
            ("/settings", Route::Settings),
        ];
        for (url, expected) in cases {
            assert_eq!(Route::parse(url), expected, "url: {url}");
        }
    }

    #[test]
    fn tolerates_single_trailing_slash_query_and_fragment() {
        assert_eq!(Route::parse("/dashboard/"), Route::Dashboard);
        assert_eq!(Route::parse("/organizations/7/"), org("7"));
        assert_eq!(Route::parse("/organizations?q=x"), Route::Organizations);
        assert_eq!(Route::parse("/settings#theme"), Route::Settings);
        assert_eq!(Route::parse("/?a=1#b"), Route::Home);
    }

    #[test]
    fn new_is_never_an_organization_id() {
        assert_eq!(
            Route::parse("/organizations/new"),
            Route::CreateOrganization
        );
    }

    #[test]
    fn unknown_or_malformed_paths_are_not_found() {
        for url in [
            "",
            "/404",
            "/nope",
            "dashboard",
            "//",
            "/dashboard//",
            "/organizations//new",
            "/organizations/a/b",
            "/organizations/new/extra",
            "/organizations/a b",
            "/organizations/a%2Fb",
            "/organizations/%D0%B0",
            "/Dashboard",
            "/profile/edit",
        ] {
            assert_eq!(Route::parse(url), Route::NotFound, "url: {url}");
        }
    }

    #[test]
    fn organization_id_rejects_empty_and_reserved_characters() {
        for raw in ["", "a/b", "a b", "a?b", "a#b", "a%20b", "а"] {
            assert!(OrganizationId::parse(raw).is_none(), "raw: {raw:?}");
        }
        assert!(OrganizationId::parse("Az09-._~").is_some());
    }

    #[test]
    fn from_href_extracts_the_path_from_absolute_urls() {
        let cases = [
            ("http://localhost:8080/", Route::Home),
            ("http://localhost:8080", Route::Home),
            ("http://localhost:8080?x=1", Route::Home),
            ("https://hausweis.example/dashboard", Route::Dashboard),
            (
                "https://hausweis.example/organizations/42?tab=a#top",
                org("42"),
            ),
            (
                "https://hausweis.example/organizations/new/",
                Route::CreateOrganization,
            ),
            ("https://hausweis.example/unknown", Route::NotFound),
        ];
        for (href, expected) in cases {
            assert_eq!(Route::from_href(href), expected, "href: {href}");
        }
    }

    #[test]
    fn from_href_does_not_mistake_a_query_for_an_authority() {
        assert_eq!(
            Route::from_href("/settings?next=http://evil/x"),
            Route::Settings
        );
        assert_eq!(Route::from_href("/dashboard#a://b"), Route::Dashboard);
    }

    #[test]
    fn every_section_lands_on_a_route_of_the_same_section() {
        for section in Section::ALL {
            assert_eq!(section.route().section(), Some(section));
        }
    }

    #[test]
    fn organization_subroutes_share_one_section() {
        for route in [Route::Organizations, Route::CreateOrganization, org("1")] {
            assert_eq!(route.section(), Some(Section::Organizations));
        }
        assert_eq!(Route::NotFound.section(), None);
    }
}
