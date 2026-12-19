//! Local deterministic provider. No `fetch`/XHR, no real personal data.
use std::cell::{Cell, RefCell};

use super::{ApiError, ApiFuture, OrganizationApi};
use crate::domain::{
    NewOrganization, Organization, OrganizationId, OrganizationKind, OrganizationStatus,
};
use crate::frp::sleep;

const DAY: i64 = 86_400;
/// 2026-01-01T00:00:00Z — the fixed origin of all mock dates.
const SEED_BASE: i64 = 1_767_225_600;
/// 2026-03-01T00:00:00Z — created organizations get `CREATED_BASE + seq hours`.
const CREATED_BASE: i64 = SEED_BASE + 59 * DAY;
const MAX_LATENCY_MS: u32 = 5_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    /// Seeded data, every operation succeeds.
    #[default]
    Success,
    /// No organizations yet; creating works.
    Empty,
    /// Every operation fails with [`ApiError::Unavailable`].
    Error,
    /// The first call of each operation fails, later calls succeed (demonstrates retry).
    Flaky,
    /// Operations never complete: exercises the client-side deadline ([`ApiError::Timeout`]).
    Hang,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MockConfig {
    pub scenario: Scenario,
    pub latency_ms: u32,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            scenario: Scenario::Success,
            latency_ms: 400,
        }
    }
}

impl MockConfig {
    /// Parses `?mock=success|empty|error|flaky|hang&latency=<ms>`; unknown input falls
    /// back to defaults.
    pub fn from_query(query: &str) -> Self {
        let mut config = Self::default();
        for pair in query.trim_start_matches('?').split('&') {
            match pair.split_once('=') {
                Some(("mock", "success")) => config.scenario = Scenario::Success,
                Some(("mock", "empty")) => config.scenario = Scenario::Empty,
                Some(("mock", "error")) => config.scenario = Scenario::Error,
                Some(("mock", "flaky")) => config.scenario = Scenario::Flaky,
                Some(("mock", "hang")) => config.scenario = Scenario::Hang,
                Some(("latency", ms)) => {
                    if let Ok(ms) = ms.parse::<u32>() {
                        config.latency_ms = ms.min(MAX_LATENCY_MS);
                    }
                }
                _ => {}
            }
        }
        config
    }
}

#[derive(Clone, Copy)]
enum Op {
    List = 1,
    Create = 2,
    Get = 4,
}

pub struct MockOrganizationApi {
    config: MockConfig,
    store: RefCell<Vec<Organization>>,
    next_seq: Cell<u32>,
    /// Bitmask of operations that already failed once in the `Flaky` scenario.
    flaked: Cell<u8>,
}

impl MockOrganizationApi {
    pub fn new(config: MockConfig) -> Self {
        let seeds = match config.scenario {
            Scenario::Empty => Vec::new(),
            _ => seed(),
        };
        Self {
            config,
            next_seq: Cell::new(seeds.len() as u32 + 1),
            store: RefCell::new(seeds),
            flaked: Cell::new(0),
        }
    }

    async fn gate(&self, op: Op) -> Result<(), ApiError> {
        sleep(self.config.latency_ms).await;
        match self.config.scenario {
            Scenario::Error => Err(ApiError::Unavailable),
            Scenario::Hang => {
                std::future::pending::<()>().await;
                Ok(())
            }
            Scenario::Flaky if self.flaked.get() & op as u8 == 0 => {
                self.flaked.set(self.flaked.get() | op as u8);
                Err(ApiError::Unavailable)
            }
            _ => Ok(()),
        }
    }
}

impl OrganizationApi for MockOrganizationApi {
    fn list_organizations(&self) -> ApiFuture<'_, Result<Vec<Organization>, ApiError>> {
        Box::pin(async move {
            self.gate(Op::List).await?;
            Ok(self.store.borrow().clone())
        })
    }

    fn create_organization(
        &self,
        new: NewOrganization,
    ) -> ApiFuture<'_, Result<Organization, ApiError>> {
        Box::pin(async move {
            self.gate(Op::Create).await?;
            let seq = self.next_seq.get();
            self.next_seq.set(seq + 1);
            let organization = Organization {
                id: OrganizationId::parse(&format!("org-{seq:04}")).expect("mock ids are valid"),
                display_name: new.display_name,
                kind: new.kind,
                status: OrganizationStatus::Active,
                registration_number: new.registration_number,
                created_at: CREATED_BASE + i64::from(seq) * 3_600,
                owner_name: "Тестовый владелец (вы)".to_owned(),
            };
            self.store.borrow_mut().push(organization.clone());
            Ok(organization)
        })
    }

    fn get_organization(
        &self,
        id: &OrganizationId,
    ) -> ApiFuture<'_, Result<Organization, ApiError>> {
        let id = id.clone();
        Box::pin(async move {
            self.gate(Op::Get).await?;
            self.store
                .borrow()
                .iter()
                .find(|organization| organization.id == id)
                .cloned()
                .ok_or(ApiError::NotFound)
        })
    }
}

fn seed() -> Vec<Organization> {
    let make = |n: u32, name: &str, kind, status, number: Option<&str>, owner: &str, day: i64| {
        Organization {
            id: OrganizationId::parse(&format!("org-{n:04}")).expect("mock ids are valid"),
            display_name: name.to_owned(),
            kind,
            status,
            registration_number: number.map(str::to_owned),
            created_at: SEED_BASE + day * DAY,
            owner_name: owner.to_owned(),
        }
    };
    use OrganizationKind::{Company, SoleProprietor};
    use OrganizationStatus::{Active, Suspended};
    vec![
        make(
            1,
            "Демо Управляющая компания",
            Company,
            Active,
            Some("DEMO-0001"),
            "Тестовый Владелец А",
            11,
        ),
        make(
            2,
            "ИП Демонстрационный",
            SoleProprietor,
            Active,
            Some("DEMO-0002"),
            "Тестовый Владелец Б",
            27,
        ),
        make(
            3,
            "Демо Сервис Дом",
            Company,
            Suspended,
            Some("DEMO-0003"),
            "Тестовый Владелец В",
            40,
        ),
        make(
            4,
            "Тестовый подрядчик",
            Company,
            Active,
            None,
            "Тестовый Владелец Г",
            52,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frp::block_on;

    fn api(scenario: Scenario) -> MockOrganizationApi {
        MockOrganizationApi::new(MockConfig {
            scenario,
            latency_ms: 0,
        })
    }

    fn new_org(name: &str) -> NewOrganization {
        NewOrganization {
            display_name: name.to_owned(),
            kind: OrganizationKind::Company,
            registration_number: None,
        }
    }

    #[test]
    fn config_from_query() {
        assert_eq!(MockConfig::from_query(""), MockConfig::default());
        let c = MockConfig::from_query("?mock=empty&latency=0");
        assert_eq!((c.scenario, c.latency_ms), (Scenario::Empty, 0));
        let c = MockConfig::from_query("mock=error&x=1&latency=99999");
        assert_eq!(
            (c.scenario, c.latency_ms),
            (Scenario::Error, MAX_LATENCY_MS)
        );
        assert_eq!(
            MockConfig::from_query("?mock=bogus&latency=abc"),
            MockConfig::default()
        );
    }

    #[test]
    fn success_lists_deterministic_seed() {
        let first = block_on(api(Scenario::Success).list_organizations()).unwrap();
        let second = block_on(api(Scenario::Success).list_organizations()).unwrap();
        assert_eq!(first.len(), 4);
        assert_eq!(first, second);
    }

    #[test]
    fn empty_lists_nothing_but_accepts_creation() {
        let api = api(Scenario::Empty);
        assert!(block_on(api.list_organizations()).unwrap().is_empty());
        let created = block_on(api.create_organization(new_org("Первая"))).unwrap();
        assert_eq!(created.id.as_str(), "org-0001");
        assert_eq!(block_on(api.list_organizations()).unwrap(), vec![created]);
    }

    #[test]
    fn created_organization_is_stored_with_next_id() {
        let api = api(Scenario::Success);
        let created = block_on(api.create_organization(new_org("Новая"))).unwrap();
        assert_eq!(created.id.as_str(), "org-0005");
        assert_eq!(created.status, OrganizationStatus::Active);
        let fetched = block_on(api.get_organization(&created.id)).unwrap();
        assert_eq!(fetched, created);
        assert_eq!(block_on(api.list_organizations()).unwrap().len(), 5);
    }

    #[test]
    fn get_unknown_is_not_found() {
        let id = OrganizationId::parse("org-9999").unwrap();
        assert_eq!(
            block_on(api(Scenario::Success).get_organization(&id)),
            Err(ApiError::NotFound)
        );
    }

    #[test]
    fn error_scenario_fails_every_operation() {
        let api = api(Scenario::Error);
        let id = OrganizationId::parse("org-0001").unwrap();
        assert_eq!(
            block_on(api.list_organizations()),
            Err(ApiError::Unavailable)
        );
        assert_eq!(
            block_on(api.create_organization(new_org("X"))),
            Err(ApiError::Unavailable)
        );
        assert_eq!(
            block_on(api.get_organization(&id)),
            Err(ApiError::Unavailable)
        );
        assert_eq!(
            block_on(api.list_organizations()),
            Err(ApiError::Unavailable)
        );
    }

    #[test]
    fn flaky_fails_each_operation_once() {
        let api = api(Scenario::Flaky);
        assert_eq!(
            block_on(api.list_organizations()),
            Err(ApiError::Unavailable)
        );
        assert!(block_on(api.list_organizations()).is_ok());
        assert_eq!(
            block_on(api.create_organization(new_org("X"))),
            Err(ApiError::Unavailable)
        );
        assert!(block_on(api.create_organization(new_org("X"))).is_ok());
        // a failed create stored nothing
        assert_eq!(block_on(api.list_organizations()).unwrap().len(), 5);
    }
}
