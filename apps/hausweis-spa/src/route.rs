//! Pure URL-to-route model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route { #[default] Home, Organizations, CreateOrganization, NotFound }
impl Route {
    pub fn parse(path: &str) -> Self {
        match path.trim_end_matches('/') { "" | "/" => Self::Home, "/organizations" => Self::Organizations, "/organizations/new" => Self::CreateOrganization, _ => Self::NotFound }
    }
    pub fn to_path(self) -> String {
        match self { Self::Home => "/".into(), Self::Organizations => "/organizations".into(), Self::CreateOrganization => "/organizations/new".into(), Self::NotFound => "/404".into() }
    }
}
