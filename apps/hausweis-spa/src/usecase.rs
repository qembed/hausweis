//! Use-case models. Each model owns the facts of one screen (`Mutable`s), derives
//! everything else through pure functions/signals and owns its async effects, so an
//! effect never outlives the screen unless it is explicitly detached.
//!
//! Models never touch the DOM and depend on the API *port*, not on a provider.
use std::{cell::RefCell, future::Future, rc::Rc};

use futures_signals::{
    map_ref,
    signal::{Mutable, Signal, SignalExt},
};

use crate::{
    api::{Api, ApiError},
    domain::{
        FormErrors, NewOrganization, Organization, OrganizationId, OrganizationKind,
        filter_organizations, validate,
    },
    frp::{Task, spawn, spawn_detached, timeout},
    state::{NoticeKind, Notices},
};

/// Deadline of every API call. A hung request must not leave a screen in
/// `Loading`/`Submitting` forever: it ends as the retryable [`ApiError::Timeout`].
pub const REQUEST_TIMEOUT_MS: u32 = 10_000;

async fn within_deadline<T>(
    call: impl Future<Output = Result<T, ApiError>>,
) -> Result<T, ApiError> {
    timeout(REQUEST_TIMEOUT_MS, call)
        .await
        .unwrap_or(Err(ApiError::Timeout))
}

/// Lifecycle of one data load. "Empty" is not a state: it is derived from the data.
#[derive(Clone, Debug, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(ApiError),
}

// --- organization list -------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum ListView {
    Loading,
    Failed(ApiError),
    /// Loaded, but there are no organizations at all.
    Empty,
    /// Organizations exist, but search/filter hides all of them.
    NoMatches,
    Rows(Vec<Organization>),
}

pub fn select_list_view(
    load: &Load<Rc<Vec<Organization>>>,
    query: &str,
    active_only: bool,
) -> ListView {
    match load {
        Load::Loading => ListView::Loading,
        Load::Failed(error) => ListView::Failed(*error),
        Load::Ready(all) if all.is_empty() => ListView::Empty,
        Load::Ready(all) => {
            let rows = filter_organizations(all, query, active_only);
            if rows.is_empty() {
                ListView::NoMatches
            } else {
                ListView::Rows(rows)
            }
        }
    }
}

/// `query` and `active_only` are *inputs* the view writes; the load result is owned by
/// the model's effect and exposed to views only as a signal.
pub struct OrganizationList {
    api: Api,
    load: Mutable<Load<Rc<Vec<Organization>>>>,
    pub query: Mutable<String>,
    pub active_only: Mutable<bool>,
    /// Owner of the in-flight request; replacing it cancels the previous one.
    task: RefCell<Option<Task>>,
}

impl OrganizationList {
    pub fn new(api: Api) -> Rc<Self> {
        let model = Rc::new(Self {
            api,
            load: Mutable::new(Load::Loading),
            query: Mutable::default(),
            active_only: Mutable::default(),
            task: RefCell::default(),
        });
        model.reload();
        model
    }

    /// (Re)loads the list; also the retry action after a failure.
    pub fn reload(&self) {
        self.load.set(Load::Loading);
        let (api, load) = (self.api.clone(), self.load.clone());
        let task = spawn(async move {
            load.set(match within_deadline(api.list_organizations()).await {
                Ok(all) => Load::Ready(Rc::new(all)),
                Err(error) => Load::Failed(error),
            });
        });
        *self.task.borrow_mut() = Some(task);
    }

    pub fn reset_filters(&self) {
        self.query.set_neq(String::new());
        self.active_only.set_neq(false);
    }

    pub fn view_signal(&self) -> impl Signal<Item = ListView> + use<> {
        map_ref! {
            let load = self.load.signal_cloned(),
            let query = self.query.signal_cloned(),
            let active_only = self.active_only.signal() =>
            select_list_view(load, query, *active_only)
        }
    }
}

// --- organization detail -----------------------------------------------------------

pub struct OrganizationDetail {
    api: Api,
    id: OrganizationId,
    load: Mutable<Load<Organization>>,
    task: RefCell<Option<Task>>,
}

impl OrganizationDetail {
    pub fn load_signal(&self) -> impl Signal<Item = Load<Organization>> + use<> {
        self.load.signal_cloned()
    }

    pub fn new(api: Api, id: OrganizationId) -> Rc<Self> {
        let model = Rc::new(Self {
            api,
            id,
            load: Mutable::new(Load::Loading),
            task: RefCell::default(),
        });
        model.reload();
        model
    }

    pub fn reload(&self) {
        self.load.set(Load::Loading);
        let (api, load, id) = (self.api.clone(), self.load.clone(), self.id.clone());
        let task = spawn(async move {
            load.set(match within_deadline(api.get_organization(&id)).await {
                Ok(organization) => Load::Ready(organization),
                Err(error) => Load::Failed(error),
            });
        });
        *self.task.borrow_mut() = Some(task);
    }
}

// --- organization creation ---------------------------------------------------------

/// Lifecycle of the submission. The form fields are independent facts and are not
/// part of this enum, so the process cannot be in contradictory states.
#[derive(Clone, Debug, PartialEq)]
pub enum CreatePhase {
    Editing,
    Submitting,
    Created(Organization),
    Failed(ApiError),
}

/// `name`, `kind` and `registration` are *inputs* the view writes; whether validation
/// messages show and how the submission goes are owned by the model.
pub struct CreateOrganization {
    api: Api,
    notices: Rc<Notices>,
    pub name: Mutable<String>,
    pub kind: Mutable<Option<OrganizationKind>>,
    pub registration: Mutable<String>,
    /// Validation messages appear only after the first submit attempt.
    attempted: Mutable<bool>,
    phase: Mutable<CreatePhase>,
}

impl CreateOrganization {
    pub fn new(api: Api, notices: Rc<Notices>) -> Rc<Self> {
        Rc::new(Self {
            api,
            notices,
            name: Mutable::default(),
            kind: Mutable::default(),
            registration: Mutable::default(),
            attempted: Mutable::default(),
            phase: Mutable::new(CreatePhase::Editing),
        })
    }

    /// Derived: what to show next to each field.
    pub fn errors_signal(&self) -> impl Signal<Item = FormErrors> + use<> {
        map_ref! {
            let attempted = self.attempted.signal(),
            let name = self.name.signal_cloned(),
            let kind = self.kind.signal(),
            let registration = self.registration.signal_cloned() =>
            if *attempted {
                validate(name, *kind, registration).err().unwrap_or_default()
            } else {
                FormErrors::default()
            }
        }
    }

    pub fn is_submitting_signal(&self) -> impl Signal<Item = bool> + use<> {
        self.phase
            .signal_ref(|phase| matches!(phase, CreatePhase::Submitting))
            .dedupe()
    }

    pub fn created_signal(&self) -> impl Signal<Item = Option<Organization>> + use<> {
        self.phase
            .signal_ref(|phase| match phase {
                CreatePhase::Created(organization) => Some(organization.clone()),
                _ => None,
            })
            .dedupe_cloned()
    }

    pub fn failure_signal(&self) -> impl Signal<Item = Option<ApiError>> + use<> {
        self.phase
            .signal_ref(|phase| match phase {
                CreatePhase::Failed(error) => Some(*error),
                _ => None,
            })
            .dedupe()
    }

    /// Validates locally and, if valid, submits. A second call while a submission
    /// is running (or already succeeded) is ignored. The effect is detached: leaving
    /// the screen must not abandon a submitted request, so the outcome is also
    /// reported through application notices.
    pub fn submit(&self) {
        if matches!(
            &*self.phase.lock_ref(),
            CreatePhase::Submitting | CreatePhase::Created(_)
        ) {
            return;
        }
        self.attempted.set_neq(true);
        let Ok(new) = validate(
            &self.name.get_cloned(),
            self.kind.get(),
            &self.registration.get_cloned(),
        ) else {
            return;
        };
        self.phase.set(CreatePhase::Submitting);
        spawn_detached(submit_effect(
            self.api.clone(),
            self.notices.clone(),
            self.phase.clone(),
            new,
        ));
    }

    /// "Create another" after a success.
    pub fn reset(&self) {
        self.name.set_neq(String::new());
        self.kind.set_neq(None);
        self.registration.set_neq(String::new());
        self.attempted.set_neq(false);
        self.phase.set(CreatePhase::Editing);
    }
}

async fn submit_effect(
    api: Api,
    notices: Rc<Notices>,
    phase: Mutable<CreatePhase>,
    new: NewOrganization,
) {
    match within_deadline(api.create_organization(new)).await {
        Ok(organization) => {
            notices.push(
                NoticeKind::Success,
                format!(
                    "Тестовая организация «{}» создана. Это результат mock-операции, на сервере ничего не сохранено.",
                    organization.display_name
                ),
            );
            phase.set(CreatePhase::Created(organization));
        }
        Err(error) => {
            notices.push(
                NoticeKind::Error,
                format!(
                    "Не удалось создать организацию. {}",
                    error.user_message_for_write()
                ),
            );
            phase.set(CreatePhase::Failed(error));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::mock::{MockConfig, MockOrganizationApi, Scenario};

    fn api(scenario: Scenario) -> Api {
        Rc::new(MockOrganizationApi::new(MockConfig {
            scenario,
            latency_ms: 0,
        }))
    }

    fn rows(view: &ListView) -> usize {
        match view {
            ListView::Rows(rows) => rows.len(),
            _ => 0,
        }
    }

    #[test]
    fn list_view_is_derived_from_load_and_filters() {
        let all = Rc::new(crate::api::mock::MockOrganizationApi::new(MockConfig {
            scenario: Scenario::Success,
            latency_ms: 0,
        }));
        let data = Rc::new(
            crate::frp::block_on(crate::api::OrganizationApi::list_organizations(&*all)).unwrap(),
        );

        assert_eq!(
            select_list_view(&Load::Loading, "", false),
            ListView::Loading
        );
        assert_eq!(
            select_list_view(&Load::Failed(ApiError::Unavailable), "", false),
            ListView::Failed(ApiError::Unavailable)
        );
        assert_eq!(
            select_list_view(&Load::Ready(Rc::new(vec![])), "", false),
            ListView::Empty
        );
        assert_eq!(
            rows(&select_list_view(&Load::Ready(data.clone()), "", false)),
            4
        );
        assert_eq!(
            rows(&select_list_view(&Load::Ready(data.clone()), "", true)),
            3
        );
        assert_eq!(
            select_list_view(&Load::Ready(data.clone()), "нет такой", false),
            ListView::NoMatches
        );
    }

    #[test]
    fn list_loads_per_scenario_and_retry_reloads() {
        let model = OrganizationList::new(api(Scenario::Success));
        assert!(matches!(&*model.load.lock_ref(), Load::Ready(all) if all.len() == 4));

        let model = OrganizationList::new(api(Scenario::Empty));
        assert!(matches!(&*model.load.lock_ref(), Load::Ready(all) if all.is_empty()));

        let model = OrganizationList::new(api(Scenario::Error));
        assert_eq!(*model.load.lock_ref(), Load::Failed(ApiError::Unavailable));
        model.reload();
        assert_eq!(*model.load.lock_ref(), Load::Failed(ApiError::Unavailable));

        let model = OrganizationList::new(api(Scenario::Flaky));
        assert_eq!(*model.load.lock_ref(), Load::Failed(ApiError::Unavailable));
        model.reload();
        assert!(matches!(&*model.load.lock_ref(), Load::Ready(all) if all.len() == 4));
    }

    #[test]
    fn hung_loads_end_in_a_retryable_timeout() {
        let list = OrganizationList::new(api(Scenario::Hang));
        assert_eq!(*list.load.lock_ref(), Load::Failed(ApiError::Timeout));

        let id = OrganizationId::parse("org-0001").unwrap();
        let detail = OrganizationDetail::new(api(Scenario::Hang), id);
        assert_eq!(*detail.load.lock_ref(), Load::Failed(ApiError::Timeout));

        assert!(ApiError::Timeout.is_retryable());
    }

    #[test]
    fn reset_filters_clears_both() {
        let model = OrganizationList::new(api(Scenario::Success));
        model.query.set("x".into());
        model.active_only.set(true);
        model.reset_filters();
        assert_eq!(
            (model.query.get_cloned().as_str(), model.active_only.get()),
            ("", false)
        );
    }

    #[test]
    fn detail_found_not_found_and_unavailable() {
        let id = |s| OrganizationId::parse(s).unwrap();
        let found = OrganizationDetail::new(api(Scenario::Success), id("org-0001"));
        assert!(matches!(&*found.load.lock_ref(), Load::Ready(o) if o.id.as_str() == "org-0001"));

        let missing = OrganizationDetail::new(api(Scenario::Success), id("org-0999"));
        assert_eq!(*missing.load.lock_ref(), Load::Failed(ApiError::NotFound));

        let down = OrganizationDetail::new(api(Scenario::Error), id("org-0001"));
        assert_eq!(*down.load.lock_ref(), Load::Failed(ApiError::Unavailable));
    }

    fn form(scenario: Scenario) -> (Rc<CreateOrganization>, Rc<Notices>) {
        let notices = Rc::new(Notices::default());
        (
            CreateOrganization::new(api(scenario), notices.clone()),
            notices,
        )
    }

    #[test]
    fn invalid_submit_stays_in_editing_and_reveals_errors() {
        let (form, notices) = form(Scenario::Success);
        form.submit();
        assert_eq!(*form.phase.lock_ref(), CreatePhase::Editing);
        assert!(form.attempted.get());
        assert!(notices.snapshot().is_empty());
    }

    #[test]
    fn valid_submit_creates_and_notifies() {
        let (form, notices) = form(Scenario::Success);
        form.name.set("  Новая УК  ".into());
        form.kind.set(Some(OrganizationKind::Company));
        form.submit();
        match &*form.phase.lock_ref() {
            CreatePhase::Created(org) => {
                assert_eq!(org.display_name, "Новая УК");
                assert_eq!(org.id.as_str(), "org-0005");
            }
            other => panic!("unexpected phase {other:?}"),
        }
        assert_eq!(notices.snapshot().len(), 1);
        assert_eq!(notices.snapshot()[0].kind, NoticeKind::Success);
    }

    #[test]
    fn failed_submit_can_be_retried() {
        let (form, notices) = form(Scenario::Flaky);
        form.name.set("Новая".into());
        form.kind.set(Some(OrganizationKind::SoleProprietor));
        form.submit();
        assert_eq!(
            *form.phase.lock_ref(),
            CreatePhase::Failed(ApiError::Unavailable)
        );
        assert_eq!(notices.snapshot()[0].kind, NoticeKind::Error);
        form.submit();
        assert!(matches!(&*form.phase.lock_ref(), CreatePhase::Created(_)));
    }

    #[test]
    fn hung_submit_times_out_and_warns_that_the_result_is_unknown() {
        let (form, notices) = form(Scenario::Hang);
        form.name.set("Новая".into());
        form.kind.set(Some(OrganizationKind::Company));
        form.submit();
        assert_eq!(
            *form.phase.lock_ref(),
            CreatePhase::Failed(ApiError::Timeout)
        );
        let notice = &notices.snapshot()[0];
        assert_eq!(notice.kind, NoticeKind::Error);
        assert!(notice.text.contains("проверьте результат перед повтором"));
    }

    #[test]
    fn submit_is_ignored_while_submitting_or_after_success() {
        let (form, _) = form(Scenario::Success);
        form.name.set("Новая".into());
        form.kind.set(Some(OrganizationKind::Company));

        form.phase.set(CreatePhase::Submitting);
        form.submit();
        assert_eq!(
            *form.phase.lock_ref(),
            CreatePhase::Submitting,
            "no second request is started"
        );

        form.phase.set(CreatePhase::Editing);
        form.submit();
        let created = form.phase.get_cloned();
        form.submit();
        assert_eq!(form.phase.get_cloned(), created, "no duplicate creation");
    }

    #[test]
    fn reset_returns_to_a_clean_form() {
        let (form, _) = form(Scenario::Success);
        form.name.set("Новая".into());
        form.kind.set(Some(OrganizationKind::Company));
        form.submit();
        form.reset();
        assert_eq!(*form.phase.lock_ref(), CreatePhase::Editing);
        assert_eq!(form.name.get_cloned(), "");
        assert_eq!(form.kind.get(), None);
        assert!(!form.attempted.get());
    }
}
