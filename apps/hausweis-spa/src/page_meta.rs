//! Pure, user-visible names of sections and pages (tab title, navigation labels).
use crate::route::{Route, Section};

pub const APP_NAME: &str = "hAusWeis";

pub fn section_label(section: Section) -> &'static str {
    match section {
        Section::Home => "Главная",
        Section::Dashboard => "Dashboard",
        Section::Organizations => "Организации",
        Section::Profile => "Профиль",
        Section::Settings => "Настройки",
    }
}

pub fn page_title(route: &Route) -> &'static str {
    match route {
        Route::CreateOrganization => "Создание организации",
        Route::Organization(_) => "Карточка организации",
        Route::NotFound => "Страница не найдена",
        Route::Home => section_label(Section::Home),
        Route::Dashboard => section_label(Section::Dashboard),
        Route::Organizations => section_label(Section::Organizations),
        Route::Profile => section_label(Section::Profile),
        Route::Settings => section_label(Section::Settings),
    }
}

/// Text of `document.title`: the page first, the application last.
pub fn document_title(route: &Route) -> String {
    format!("{} — {APP_NAME}", page_title(route))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::OrganizationId;

    fn every_route() -> Vec<Route> {
        vec![
            Route::Home,
            Route::Dashboard,
            Route::Organizations,
            Route::CreateOrganization,
            Route::Organization(OrganizationId::parse("org-0001").unwrap()),
            Route::Profile,
            Route::Settings,
            Route::NotFound,
        ]
    }

    #[test]
    fn every_route_has_a_distinct_non_empty_title() {
        let titles: Vec<&str> = every_route().iter().map(page_title).collect();
        assert!(titles.iter().all(|title| !title.is_empty()));
        let mut unique = titles.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), titles.len(), "titles: {titles:?}");
    }

    #[test]
    fn document_title_puts_the_page_before_the_application() {
        assert_eq!(document_title(&Route::Dashboard), "Dashboard — hAusWeis");
        assert_eq!(
            document_title(&Route::NotFound),
            "Страница не найдена — hAusWeis"
        );
    }
}
