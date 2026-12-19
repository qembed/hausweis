//! Organizations screens. Views bind signals of the use-case models and forward
//! events to them; they start no effects themselves.
use std::rc::Rc;

use dominator::{Dom, EventOptions, events, html, text};
use futures_signals::signal::{SignalExt, always};

use crate::{
    api::ApiError,
    domain::{
        FormErrors, KindError, NameError, Organization, OrganizationId, OrganizationKind,
        OrganizationStatus, RegistrationError, format_date,
    },
    route::Route,
    state::AppContext,
    ui::{
        Field, Tone, Variant, alert, badge, button, card, checkbox, disabled_when, empty_state,
        route_link, select_field, spinner, submit_button, table, text_field,
    },
    usecase::{CreateOrganization, ListView, Load, OrganizationDetail, OrganizationList},
};

// --- shared presentation helpers -------------------------------------------------

fn kind_label(kind: OrganizationKind) -> &'static str {
    match kind {
        OrganizationKind::Company => "Компания",
        OrganizationKind::SoleProprietor => "Индивидуальный предприниматель",
    }
}

fn status_badge(status: OrganizationStatus) -> Dom {
    match status {
        OrganizationStatus::Active => badge("Активна", Tone::Success),
        OrganizationStatus::Suspended => badge("Приостановлена", Tone::Warning),
    }
}

fn link_button(route: Route, label: &str, variant: Variant) -> Dom {
    let class = match variant {
        Variant::Primary => "btn-primary",
        Variant::Secondary => "btn-secondary",
        Variant::Ghost => "btn-ghost",
    };
    route_link(route, |dom| dom.class("btn").class(class).text(label))
}

fn retry_button(on_click: impl Fn() + 'static) -> Dom {
    button("Повторить", Variant::Secondary)
        .event(move |_: events::Click| on_click())
        .into_dom()
}

fn page_header(title: &str, actions: Vec<Dom>) -> Dom {
    html!("div", {
        .class("page-header")
        .child(html!("h1", { .class("page-title").text(title) }))
        .child(html!("div", { .class("page-actions").children(actions) }))
    })
}

fn mock_note() -> Dom {
    html!("p", {
        .class("footnote")
        .text("Данные тестовые: они генерируются локальным mock-провайдером и не связаны с сервером.")
    })
}

// --- list ------------------------------------------------------------------------

pub fn organizations_list(ctx: &AppContext) -> Dom {
    let model = OrganizationList::new(ctx.api.clone());

    html!("section", {
        .class("content")
        .children([
            page_header(
                "Организации",
                vec![link_button(Route::CreateOrganization, "Создать организацию", Variant::Primary)],
            ),
            html!("div", {
                .class("filters")
                .children([
                    text_field(
                        Field { id: "org-search", label: "Поиск", hint: None },
                        "search",
                        model.query.clone(),
                        always(None),
                    ),
                    checkbox("org-active-only", "Только активные", model.active_only.clone()),
                ])
            }),
            html!("div", {
                .child_signal(model.view_signal().map({
                    let model = model.clone();
                    move |view| Some(render_list_view(&model, view))
                }))
            }),
            mock_note(),
        ])
    })
}

fn render_list_view(model: &Rc<OrganizationList>, view: ListView) -> Dom {
    match view {
        ListView::Loading => spinner("Загружаем организации…"),
        ListView::Failed(error) => alert(
            Tone::Danger,
            "Не удалось загрузить список",
            error.user_message(),
            if error.is_retryable() {
                let model = model.clone();
                vec![retry_button(move || model.reload())]
            } else {
                vec![]
            },
        ),
        ListView::Empty => empty_state(
            "Организаций пока нет",
            "Создайте первую тестовую организацию, чтобы увидеть её в списке.",
            vec![link_button(
                Route::CreateOrganization,
                "Создать организацию",
                Variant::Primary,
            )],
        ),
        ListView::NoMatches => empty_state(
            "Ничего не найдено",
            "Измените поисковый запрос или снимите фильтр.",
            vec![{
                let model = model.clone();
                button("Сбросить фильтры", Variant::Secondary)
                    .event(move |_: events::Click| model.reset_filters())
                    .into_dom()
            }],
        ),
        ListView::Rows(rows) => table(
            "Список организаций",
            &["Название", "Тип", "Статус", "Создана"],
            rows.into_iter().map(row_cells).collect(),
        ),
    }
}

fn row_cells(org: Organization) -> Vec<Dom> {
    vec![
        route_link(Route::Organization(org.id.clone()), |dom| {
            dom.text(&org.display_name)
        }),
        badge(kind_label(org.kind), Tone::Neutral),
        status_badge(org.status),
        text(&format_date(org.created_at)),
    ]
}

// --- create ----------------------------------------------------------------------

fn name_message(error: NameError) -> &'static str {
    match error {
        NameError::Empty => "Укажите название организации.",
        NameError::TooLong => "Название не должно быть длиннее 120 символов.",
    }
}

fn kind_message(error: KindError) -> &'static str {
    match error {
        KindError::Missing => "Выберите тип организации.",
    }
}

fn registration_message(error: RegistrationError) -> &'static str {
    match error {
        RegistrationError::TooLong => "Номер не должен быть длиннее 32 символов.",
    }
}

pub fn organization_create(ctx: &AppContext) -> Dom {
    let model = CreateOrganization::new(ctx.api.clone(), ctx.notices.clone());

    html!("section", {
        .class("content")
        .children([
            page_header("Создание организации", vec![]),
            alert(
                Tone::Info,
                "Тестовый режим",
                "Форма работает с локальным mock-провайдером: ничего не отправляется на сервер.",
                vec![],
            ),
        ])
        .child_signal(model.created_signal().map({
            let model = model.clone();
            move |created| {
                Some(match created {
                    Some(organization) => success_view(&model, &organization),
                    None => form_view(&model),
                })
            }
        }))
    })
}

fn form_view(model: &Rc<CreateOrganization>) -> Dom {
    let errors = model.errors_signal().broadcast();
    let kind = model.kind.clone();

    html!("form", {
        .class("form")
        .attr("novalidate", "")
        .event_with_options(&EventOptions::preventable(), {
            let model = model.clone();
            move |e: events::Submit| {
                e.prevent_default();
                model.submit();
            }
        })
        .children([
            text_field(
                Field { id: "org-name", label: "Отображаемое название", hint: None },
                "text",
                model.name.clone(),
                errors.signal_cloned().map(|e: FormErrors| e.name.map(name_message)),
            ),
            select_field(
                Field { id: "org-kind", label: "Тип организации", hint: None },
                "Выберите тип",
                &OrganizationKind::ALL.map(|k| (k.key(), kind_label(k))),
                model.kind.signal().map(|k| k.map_or("", OrganizationKind::key)),
                move |key| kind.set_neq(OrganizationKind::from_key(&key)),
                errors.signal_cloned().map(|e: FormErrors| e.kind.map(kind_message)),
            ),
            html!("div", {
                .child_signal(model.kind.signal().map(|k| k.is_some()).dedupe().map({
                    let (registration, errors) = (model.registration.clone(), errors.clone());
                    move |visible| {
                        visible.then(|| text_field(
                            Field {
                                id: "org-registration",
                                label: "Регистрационный номер",
                                hint: Some("Необязательно"),
                            },
                            "text",
                            registration.clone(),
                            errors.signal_cloned().map(|e: FormErrors| e.registration.map(registration_message)),
                        ))
                    }
                }))
            }),
            html!("div", {
                .child_signal(model.failure_signal().map({
                    let model = model.clone();
                    move |failure| failure.map(|error| failure_alert(&model, error))
                }))
            }),
            html!("div", {
                .class("form-actions")
                .child(disabled_when(submit_button(), model.is_submitting_signal())
                    .text_signal(model.is_submitting_signal().map(|submitting| {
                        if submitting { "Отправка…" } else { "Создать организацию" }
                    }))
                    .into_dom())
                .child(link_button(Route::Organizations, "Отмена", Variant::Ghost))
            }),
        ])
    })
}

fn failure_alert(model: &Rc<CreateOrganization>, error: ApiError) -> Dom {
    alert(
        Tone::Danger,
        "Не удалось создать организацию",
        error.user_message_for_write(),
        if error.is_retryable() {
            let model = model.clone();
            vec![retry_button(move || model.submit())]
        } else {
            vec![]
        },
    )
}

fn success_view(model: &Rc<CreateOrganization>, organization: &Organization) -> Dom {
    html!("div", {
        .class("stack")
        .children([
            alert(
                Tone::Success,
                "Тестовая организация создана",
                "Это результат mock-операции: на сервере ничего не сохранено.",
                vec![],
            ),
            card(
                Some(&organization.display_name),
                vec![html!("div", {
                    .class("form-actions")
                    .children([
                        link_button(
                            Route::Organization(organization.id.clone()),
                            "Открыть карточку",
                            Variant::Primary,
                        ),
                        link_button(Route::Organizations, "К списку", Variant::Secondary),
                        {
                            let model = model.clone();
                            button("Создать ещё", Variant::Ghost)
                                .event(move |_: events::Click| model.reset())
                                .into_dom()
                        },
                    ])
                })],
            ),
        ])
    })
}

// --- detail ----------------------------------------------------------------------

pub fn organization_detail(ctx: &AppContext, id: OrganizationId) -> Dom {
    let model = OrganizationDetail::new(ctx.api.clone(), id);

    html!("section", {
        .class("content")
        .children([
            page_header(
                "Карточка организации",
                vec![link_button(Route::Organizations, "К списку", Variant::Ghost)],
            ),
            html!("div", {
                .child_signal(model.load.signal_cloned().map({
                    let model = model.clone();
                    move |load| Some(render_detail(&model, load))
                }))
            }),
            mock_note(),
        ])
    })
}

fn render_detail(model: &Rc<OrganizationDetail>, load: Load<Organization>) -> Dom {
    match load {
        Load::Loading => spinner("Загружаем организацию…"),
        Load::Failed(ApiError::NotFound) => empty_state(
            "Организация не найдена",
            "Возможно, она была удалена или ссылка неверна. Созданные в тестовом режиме организации хранятся только до перезагрузки страницы.",
            vec![link_button(
                Route::Organizations,
                "К списку организаций",
                Variant::Primary,
            )],
        ),
        Load::Failed(error) => alert(
            Tone::Danger,
            "Не удалось загрузить организацию",
            error.user_message(),
            if error.is_retryable() {
                let model = model.clone();
                vec![retry_button(move || model.reload())]
            } else {
                vec![]
            },
        ),
        Load::Ready(org) => html!("div", {
            .class("stack")
            .children([
                card(Some(&org.display_name), vec![details(&org)]),
                card(
                    Some("Участники"),
                    vec![empty_state(
                        "Управление участниками появится позже",
                        "Для него ещё нет согласованных backend-контрактов.",
                        vec![],
                    )],
                ),
            ])
        }),
    }
}

fn details(org: &Organization) -> Dom {
    let items: Vec<(&str, Dom)> = vec![
        ("Тип", text(kind_label(org.kind))),
        ("Статус", status_badge(org.status)),
        (
            "Регистрационный номер",
            text(org.registration_number.as_deref().unwrap_or("—")),
        ),
        ("Создана", text(&format_date(org.created_at))),
        ("Владелец (тестовые данные)", text(&org.owner_name)),
    ];
    let cells: Vec<Dom> = items
        .into_iter()
        .flat_map(|(term, value)| [html!("dt", { .text(term) }), html!("dd", { .child(value) })])
        .collect();
    html!("dl", {
        .class("details")
        .children(cells)
    })
}
