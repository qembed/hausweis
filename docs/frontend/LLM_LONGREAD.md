# hAusWeis Frontend — LLM Engineering Longread

> **Назначение:** расширенная рабочая инструкция для LLM-агентов, которые проектируют, генерируют, изменяют или проверяют frontend hAusWeis.
>
> **Обязательное чтение:** сначала \`docs/frontend/LLM.md\`, затем этот документ перед любой frontend-задачей.
>
> **Статус:** companion/longread к существующим правилам. Он не заменяет и не отменяет \`LLM.md\`, \`frontend-dominator-frp.md\` или \`spa-foundation.md\`.

---

## Оглавление

1. [Роль агента и границы ответственности](#1-роль-агента-и-границы-ответственности)
2. [Иерархия документов и разрешение противоречий](#2-иерархия-документов-и-разрешение-противоречий)
3. [Контекст продукта и архитектуры hAusWeis](#3-контекст-продукта-и-архитектуры-hausweis)
4. [Технологический профиль frontend](#4-технологический-профиль-frontend)
5. [FRP как обязательная модель приложения](#5-frp-как-обязательная-модель-приложения)
6. [Факты, состояние и владение данными](#6-факты-состояние-и-владение-данными)
7. [Чистые решения и производные сигналы](#7-чистые-решения-и-производные-сигналы)
8. [Dominator View и управление DOM](#8-dominator-view-и-управление-dom)
9. [События и команды](#9-события-и-команды)
10. [Асинхронность, эффекты и жизненный цикл](#10-асинхронность-эффекты-и-жизненный-цикл)
11. [Коллекции и идентичность элементов](#11-коллекции-и-идентичность-элементов)
12. [Маршрутизация и URL](#12-маршрутизация-и-url)
13. [API boundary, Protobuf и ConnectRPC](#13-api-boundary-protobuf-и-connectrpc)
14. [Mock-only режим и интеграция с backend](#14-mock-only-режим-и-интеграция-с-backend)
15. [Дизайн-система, доступность и UX](#15-дизайн-система-доступность-и-ux)
16. [Структура кода и направление зависимостей](#16-структура-кода-и-направление-зависимостей)
17. [Тестирование и проверки](#17-тестирование-и-проверки)
18. [Пошаговый алгоритм реализации задачи](#18-пошаговый-алгоритм-реализации-задачи)
19. [Code review: типовые нарушения](#19-code-review-типовые-нарушения)
20. [Definition of Done](#20-definition-of-done)
21. [Что делать при неопределённости](#21-что-делать-при-неопределённости)
22. [Краткая памятка для агента](#22-краткая-памятка-для-агента)

---

## 1. Роль агента и границы ответственности

Ты — инженерный агент, работающий над frontend hAusWeis. Твоя задача — создавать поддерживаемый Rust/WASM-код, который согласован с продуктовой моделью, backend-контрактами и принятой FRP-архитектурой.

Ты не должен:
- самостоятельно переопределять согласованную архитектуру;
- придумывать backend RPC, Protobuf-поля, enum values или семантику ошибок;
- маскировать отсутствие backend-функциональности фиктивным успехом;
- добавлять зависимости только ради удобства одной задачи;
- обходить FRP-ограничения ради быстрого результата;
- превращать view в место бизнес-логики или управления сетевыми запросами;
- менять инфраструктуру сборки без необходимости и согласования;
- заявлять о выполненных проверках, которые фактически не запускались.

Владелец frontend самостоятельно определяет продуктовые и UX-решения, не зафиксированные в документации. Если задача требует новой архитектурной границы, новой зависимости, изменения API-контракта или исключения из FRP-правил — сначала опиши проблему и предложи решение владельцу.

### 1.1. Основной принцип

Сначала сохраняй инварианты системы, затем оптимизируй удобство реализации.

Если короткое решение нарушает единственный источник истины, ownership future, чистоту derivation или backend contract — оно неприемлемо, даже если выглядит проще.

## 2. Иерархия документов и разрешение противоречий

Перед изменениями используй документы в следующем порядке:

1. \`docs/frontend/spa-foundation.md\` — согласованная цель, ограничения и базовая архитектура SPA.
2. \`docs/frontend/frontend-dominator-frp.md\` — архитектурные ограничения frontend и FRP.
3. \`docs/frontend/LLM.md\` — практические правила, примеры из текущего кода и проверки.
4. Этот файл \`docs/frontend/LLM_LONGREAD.md\` — расширенное объяснение того, как применять правила вместе.
5. \`docs/frontend/LLM_HOW_TO_CODE_WITH_RUST-DOMINATOR.md\` и другие справочные материалы — дополнительные примеры и пояснения, если они не противоречат источникам выше.
6. Текущий код, тесты, Cargo manifests, lock-файлы и CI — фактическое состояние реализации.

Правила разрешения конфликтов:

- Более высокий по приоритету документ имеет преимущество перед нижестоящим.
- Конкретное, актуальное ограничение проекта имеет преимущество перед общей рекомендацией из учебного материала.
- Фактические версии библиотек в lock-файлах имеют преимущество перед примерами, написанными для другой версии.
- Код не становится архитектурным стандартом только потому, что он уже существует. Известные отклонения описаны в \`LLM.md\` и README SPA.
- Если два нормативных источника конфликтуют или непонятно, какой из них актуален, не выбирай удобный вариант самостоятельно: зафиксируй конфликт и запроси решение владельца.

Этот longread объясняет и систематизирует правила. Он не является разрешением ослаблять требования базовой инструкции.

## 3. Контекст продукта и архитектуры hAusWeis

hAusWeis — платформа сопровождения строительства частного дома в Латвии. Основной пользовательский путь включает участок, проект, план строительства, подрядчиков, выполнение этапов, доказательства работ, проверки, устранение замечаний и House Passport.

Frontend — интерфейс платформы, а не место реализации строительной нормативной логики. Он должен:
- помогать владельцу управлять строительным проектом;
- показывать актуальное состояние и историю;
- собирать и отображать документы и evidence;
- объяснять статусы, замечания и следующие действия;
- отображать результаты backend-проверок и AI-assisted risk review;
- сохранять ясное разделение между рекомендацией, экспертным решением и юридически значимым подтверждением.

Не выдавай AI-результат за решение уполномоченного специалиста. Не представляй статус Hold Point как разрешённый, если backend не вернул соответствующее авторизованное решение.

### 3.1. Архитектурные решения, обязательные для frontend

- Rust/WASM SPA на Dominator + futures-signals.
- FRP — обязательная парадигма организации состояния и UI.
- Обычные API-вызовы: ConnectRPC over HTTP(S), Protobuf.
- Браузер обращается к backend services напрямую через edge NGINX.
- NGINX — reverse proxy и TLS edge, не application Gateway/BFF.
- WebSocket — только для отдельного realtime-канала через Centrifugo; не для обычных RPC.
- Не создавать REST/JSON BFF или WebSocket adapter для RPC.
- Backend contract — источник истины для wire types и RPC semantics.
- Пока backend contract не готов для конкретного сценария, frontend использует mock provider за внутренним API port.

## 4. Технологический профиль frontend

Основной стек:
- Rust;
- \`wasm32-unknown-unknown\`;
- Dominator 0.5.38;
- futures-signals 0.3.34;
- wasm-bindgen и совместимые browser bindings;
- Rollup;
- \`@wasm-ecosystem/rollup-plugin-rust\` согласно текущему package configuration;
- CSS с централизованными design tokens.

Перед использованием API библиотеки:
1. проверь закреплённую версию в Cargo.toml/Cargo.lock;
2. проверь сигнатуру по исходникам или документации именно этой версии;
3. посмотри существующее использование в проекте;
4. проверь, доступен ли API на native и wasm target;
5. не переноси пример из другой версии без проверки.

Не внедряй Trunk, Tonic, другой UI framework или альтернативный bundler. Не обновляй Rust toolchain или crate versions в рамках обычной feature-задачи без согласования.

## 5. FRP как обязательная модель приложения

Основной граф данных:

\`\`\`text
user / browser / network event
          |
          v
thin handler or owned effect
          |
          v
authoritative facts (Mutable handles)
          |
          v
pure decisions and signal derivations
          |
          v
Dominator signal bindings
          |
          v
DOM
\`\`\`

DOM — отображение состояния, а не хранилище состояния.

### 5.1. Однонаправленный поток

Допустимое направление:
- событие сообщает о намерении;
- команда проверяет инварианты и меняет факты;
- effect выполняет I/O и передаёт результат владельцу состояния;
- derivations вычисляют представление;
- view отображает результат.

Недопустимое направление:
- читать изменяемые значения из DOM как источник истины;
- записывать derived value обратно в Mutable;
- менять DOM вручную после изменения state;
- запускать сетевые операции из signal combinator;
- хранить независимый route state, зеркалирующий URL.

### 5.2. Разделяй пять категорий

Для каждого сценария явно определи:

| Категория | Вопрос | Пример |
|---|---|---|
| Facts | Что является самостоятельным фактом? | query, выбранный фильтр, полученные серверные данные |
| Decisions | Какое решение принимается над фактами? | можно ли отправить форму |
| Derivations | Что вычисляется из фактов? | filtered rows, disabled state, page title |
| Effects | Какое внешнее действие нужно выполнить? | ConnectRPC call, timer |
| Routes | Как URL представляет текущую страницу? | ProjectDetails(project_id) |

Не называй derived value фактом только потому, что его удобно хранить отдельно.

## 6. Факты, состояние и владение данными

### 6.1. Храни только независимые факты

Для фактов используй подходящие структуры:
- \`Mutable<T>\`;
- \`MutableVec<T>\`;
- \`MutableBTreeMap<K, V>\`;
- обычные immutable values, если значение не меняется.

Не создавай второй Mutable для значения, которое всегда можно вычислить из уже существующих фактов.

Примеры дублирования:
- \`phase\` плюс \`is_submitting\`;
- \`items\` плюс вручную синхронизируемый \`items_count\`;
- URL плюс отдельный \`Mutable<Route>\`;
- исходные фильтры плюс вручную синхронизируемый список отфильтрованных строк.

### 6.2. У каждого факта один владелец записи

Определи:
- кто создаёт состояние;
- кто имеет право его менять;
- кто может только читать signal;
- какой переход является допустимым;
- как состояние уничтожается вместе с владельцем.

Результаты effects по возможности инкапсулируй. View должен получать read-only signals, а не произвольное право записать серверный результат.

### 6.3. Моделируй жизненные циклы enum

Если состояния взаимоисключающие, используй enum:
- Idle;
- Loading;
- Ready(data);
- Failed(error);
- Submitting;
- Completed.

Состав вариантов определяется конкретным use-case. Не создавай универсальный enum на все экраны, если у сценариев разные инварианты.

Избегай комбинаций bool/Option, которые допускают невозможные состояния. Match должен быть exhaustive; не скрывай новые варианты wildcard-веткой там, где они требуют отдельного поведения.

### 6.4. Используй newtypes для разных идентификаторов

ProjectId, DocumentId, ContractorId и другие семантически разные идентификаторы не должны автоматически становиться взаимозаменяемыми строками или UUID в публичных функциях. Парсинг и валидация выполняются на границе, а дальше передаются типизированные значения.

## 7. Чистые решения и производные сигналы

### 7.1. Бизнес-решения — pure functions

Pure function:
- получает все входы аргументами;
- не читает глобальные часы, URL, storage или DOM;
- не выполняет I/O;
- не меняет Mutable;
- не запускает future;
- возвращает явный результат, обычно enum или Result.

Например, решение о доступности команды должно быть одной функцией, которая используется и для отображения affordance, и для проверки самой команды.

### 7.2. Signal combinators остаются чистыми

В \`map\`, \`map_ref!\`, \`switch\`, \`filter\`, \`sort\` и других derivation combinators нельзя:
- вызывать \`set\` или \`set_neq\`;
- брать mutable lock ради изменения состояния;
- выполнять network/storage I/O;
- логировать как обязательный side effect;
- запускать задачи;
- получать меняющиеся значения скрытым \`get()\`, если они должны быть частью графа зависимостей.

Все входы, влияющие на вычисление, должны быть выражены в signal graph.

### 7.3. Используй dedupe осознанно

Перед \`child_signal\` и эффектами, которые не должны повторяться на эквивалентном значении, используй подходящий \`dedupe\` / \`dedupe_cloned\`.

Важно понимать семантику:
- \`child_signal\` заменяет дочернее поддерево при emission;
- лишнее emission может потерять фокус, локальное состояние DOM и подписки;
- dedupe должен сравнивать именно тот derived value, который определяет необходимость обновления.

Не добавляй dedupe механически везде: сначала определи, какая идентичность и эквивалентность имеют смысл.

### 7.4. Время и randomness передаются аргументами

Pure model не должна самостоятельно читать системное время, генерировать случайность или создавать внешние ID. Получи значение на boundary и передай как аргумент. Это делает логику детерминированной и тестируемой.

## 8. Dominator View и управление DOM

### 8.1. View — декларативная функция

View отвечает за:
- построение Dom;
- связывание сигналов с text, attributes и properties;
- композицию компонентов;
- отправку пользовательских событий в named methods.

View не отвечает за:
- бизнес-решения;
- сетевые запросы;
- retry policy;
- ownership task;
- ручное управление DOM;
- чтение меняющегося состояния через \`get()\` для принятия решений.

### 8.2. Статические и динамические значения

Статические значения задаются обычными методами. Динамические — соответствующими signal bindings.

Для DOM-свойств input и других контролируемых элементов используй property bindings (\`prop_signal\`), когда меняется именно DOM property (\`value\`, \`checked\`, \`disabled\`). Не путай HTML attribute и текущее интерактивное property.

### 8.3. Условный рендеринг

Используй \`child_signal\` с \`Option<Dom>\` для действительно добавляемых/удаляемых поддеревьев. Используй \`visible_signal\`/visibility-подход, когда нужно сохранить DOM node и его subscriptions. Выбирай по lifecycle и UX, не по привычке.

Не используй \`then_some(html!(...))\` для дорогого или условного DOM, если важно ленивое создание. Используй ленивую closure форму \`then(|| ...)\`.

### 8.4. Не манипулируй DOM императивно

Не используй:
- \`document.get_element_by_id\` для поиска узлов приложения;
- \`inner_html\` для обновления интерфейса;
- ручной append/remove/replace для обычного UI;
- собственный redraw loop;
- сохранение Dom/Element как альтернативного state store.

Платформенные операции вроде focus, showModal или document.title допускаются только в явно задокументированных исключениях и через соответствующую границу проекта. Новое исключение требует согласования.

### 8.5. Не паникуй при рендеринге

Не используй \`unwrap()\`, \`expect()\` или \`panic!\` в обычном пользовательском render path. Ошибки и отсутствие данных должны быть моделированы типами и показаны как состояния интерфейса.

## 9. События и команды

Event handler должен быть тонким:
1. извлечь минимальные данные события;
2. вызвать один named method или переданный callback;
3. не содержать многошаговую бизнес-логику.

Модель/команда проверяет инварианты сама. \`disabled\` у кнопки — UX affordance, не защита от повторного вызова.

Для неидемпотентной операции защита от повторного submit должна находиться внутри команды/use-case. UI должен показывать состояние отправки и блокировать повторный запуск, но серверная idempotency semantics остаётся backend responsibility.

Если нужен \`prevent_default\`, используй preventable event options в соответствии с закреплённой версией Dominator. Не предполагай, что обычный passive event handler сможет отменить browser default.

## 10. Асинхронность, эффекты и жизненный цикл

### 10.1. У каждой future есть владелец

Для каждой асинхронной задачи ответь:
- кто её запускает;
- кто владеет future;
- когда она отменяется;
- что происходит при уходе со страницы;
- что происходит при повторном запросе;
- есть ли timeout/deadline;
- как результат попадает в state;
- может ли устаревший результат перезаписать новый.

Используй согласованные в проекте механизмы task ownership:
- task slot/owner в модели;
- element-scoped future, если задача должна жить ровно столько, сколько DOM element;
- detached task только для осознанно независимой операции с application-level result handling.

Не запускай unmanaged \`spawn_local\` из view.

### 10.2. Latest-wins и ordered commands

Для поиска, фильтрации с async backend и reload обычно подходит latest-wins: новый запрос отменяет старый, а устаревший результат не должен менять экран.

Для команд, которые нельзя терять или переупорядочивать, используй подходящий ordered command channel/очередь с явным владельцем. Не используй latest-wins там, где каждый submit должен быть обработан.

### 10.3. Deadline и ошибки

Все API effects должны иметь согласованный timeout/deadline. Не оставляй экран в Loading бесконечно.

Для read timeout обычно можно предложить безопасный retry. Для write timeout результат может быть неизвестен: не сообщай пользователю, что запись точно не произошла, и не запускай повтор без idempotency semantics или проверки результата.

### 10.4. Не держи lock через await

Не удерживай \`lock_ref\` или \`lock_mut\` во время async suspension. Сними snapshot до await, затем после результата выполни короткий переход состояния.

Не захватывай Rc владельца в future, которая хранится этим же владельцем: это может создать reference cycle и не дать task/model освободиться.

### 10.5. Результат эффекта — через владельца

Effect не должен менять DOM. Он возвращает результат модели/владельцу состояния, который выполняет именованный transition. Ошибка также является частью state, а не скрытым console log.

## 11. Коллекции и идентичность элементов

Для динамических коллекций используй \`MutableVec\` / SignalVec и \`children_signal_vec\` согласно проектным примерам. Не пересоздавай весь список при изменении одной строки.

Каждый элемент должен иметь стабильную идентичность:
- типизированный ID;
- отдельное состояние строки, если оно действительно локально и независимо;
- обновление полей через signals;
- удаление/перемещение по ID, не по потенциально устаревшему индексу.

Не используй \`Mutable<Vec<T>>\` как замену signal vector для коллекций, которые часто изменяются и должны обновляться гранулярно.

Сортировка и фильтрация должны сохранять корректную идентичность. Проверяй поведение при:
- изменении одного элемента;
- вставке и удалении;
- перестановке;
- фильтрации до нуля элементов и обратно;
- повторной загрузке данных.

## 12. Маршрутизация и URL

URL — единственный источник текущего route. Используй Dominator routing API и чистое преобразование href → Route.

Не храни зеркальный \`Mutable<Route>\`, который синхронизируется с browser history.

### 12.1. Pure route model

Route parsing, serialization, matching и title decisions — pure functions. Требуются round-trip tests для поддерживаемых маршрутов.

Новый маршрут обычно требует согласованных изменений:
- Route enum;
- parser/from_href;
- serializer/to_path;
- route metadata/section/title;
- screen selection/render mapping;
- access decision;
- route tests.

Используй exhaustive match, чтобы компилятор помог обнаружить пропущенные ветви.

### 12.2. Навигация

Используй согласованные Dominator routing helpers. Не изменяй напрямую \`window.location\` или \`history\` для обычной SPA-навигации.

Внутренние ссылки должны сохранять нормальное поведение браузера: открытие в новой вкладке, Ctrl/Cmd-click, middle click и копирование адреса. Не используй helper, который безусловно перехватывает все модифицированные клики.

Shell приложения должен оставаться смонтированным, если это предусмотрено текущей архитектурой; при переходе заменяется область страницы, а не всё приложение без необходимости.

## 13. API boundary, Protobuf и ConnectRPC

### 13.1. Wire contract принадлежит backend

SPA использует generated Protobuf types и согласованные ConnectRPC client bindings. Не дублируй Protobuf сообщения вручную в frontend DTO и не придумывай поля, enum values, RPC names или error details.

Если нужный RPC отсутствует:
1. проверь актуальный proto в репозитории;
2. проверь реализацию и readiness документацию;
3. опиши gap;
4. продолжай только с mock boundary, если это допускает задача;
5. не подменяй отсутствующий RPC REST endpoint.

### 13.2. Внутренний API port

UI/use-case может зависеть от внутреннего frontend API port, чтобы mock provider и реальный adapter можно было менять через composition. Этот port — frontend abstraction, не backend contract.

Не допускай, чтобы UI напрямую зависел от конкретной mock реализации или Connect transport.

### 13.3. Ошибки и безопасность

Централизуй transport-to-domain/UI error mapping на API boundary. Не показывай пользователю внутренние сообщения сервера, stack traces, SQL, hostname, токены или секреты.

Различай:
- unauthenticated;
- permission denied;
- invalid argument/validation;
- not found;
- conflict/aborted;
- unavailable/network;
- deadline exceeded/timeout;
- internal unexpected failure.

Retry разрешён только там, где операция безопасна и semantics понятны. Не логируй access tokens, refresh tokens, presigned URLs и другие bearer capabilities.

### 13.4. Realtime

WebSocket не является transport для обычных API. Realtime подключается отдельно к Centrifugo по согласованному контракту. Не придумывай realtime channels/events, если их контракт не определён.

## 14. Mock-only режим и интеграция с backend

До стабилизации backend contracts конкретного сценария SPA остаётся mock-only:
- не выполняет реальные backend calls;
- не добавляет временный REST/JSON API;
- не изображает mock result как persisted server result;
- не хранит вымышленные DTO как окончательные wire contracts;
- использует deterministic mock data и явные test/demo labels.

Mock provider должен поддерживать нужные сценарии success, empty, error и при необходимости controlled delay. Он должен заменяться через composition/configuration, а не условными ветками по всему UI.

После готовности backend:
1. сверить API port с опубликованным Protobuf contract;
2. проверить auth, error, idempotency, timeout и pagination semantics;
3. реализовать ConnectRPC adapter;
4. оставить UI/use-case максимально неизменными;
5. добавить contract/integration tests;
6. не подключать real backend до согласования владельца.

## 15. Дизайн-система, доступность и UX

Используй централизованные design tokens и существующие UI primitives. Не создавай параллельную палитру или набор локальных значений в каждом компоненте.

Зафиксированный визуальный язык:
- светлая «чертёжная доска»;
- тонкая сетка на холодном светлом фоне;
- сдержанные бирюзовые и фиолетовые акценты;
- белые карточки со скруглениями и мягкой тенью;
- Manrope для основного текста;
- JetBrains Mono для технических меток.

Конкретные значения берутся из текущих tokens в SPA, а не копируются в компоненты.

Минимальные UX требования:
- видимый keyboard focus;
- клавиатурная навигация;
- семантическая разметка;
- labels для input;
- доступные состояния ошибок;
- понятные loading/empty/error states;
- достаточный контраст WCAG AA;
- reduced motion;
- responsive layout;
- отсутствие критичной информации, доступной только по цвету.

Компонент UI — presentation-level. Он не должен содержать domain-specific policy или самостоятельно обращаться к API.

## 16. Структура кода и направление зависимостей

Ориентировочная структура:

\`\`\`text
src/
  lib.rs
  prelude.rs
  model/       # pure frontend value types
  route/       # pure URL parsing and route types
  rules/       # pure decisions and validation
  state/       # state owners and named transitions
  api/         # ports and transport adapters
  task/        # task ownership, scopes and cancellation
  nav/         # routing integration
  components/  # reusable presentation components
  screens/     # screen-specific composition
  app.rs       # application shell and route binding
\`\`\`

Это логические границы, а не требование создавать все каталоги заранее.

Направление зависимостей:

\`\`\`text
pure model / rules
        ^
      state
        ^
   api / task
        ^
      nav
        ^
 components
        ^
     screens
        ^
       app
\`\`\`

Нижние уровни не импортируют верхние. Pure model не зависит от Dominator, web_sys, async или transport. Не создавай абстракцию, пока у неё нет реального потребителя.

## 17. Тестирование и проверки

### 17.1. Native unit tests

Покрывай:
- route parsing/serialization round-trip;
- pure validation;
- pure decisions/selectors;
- state transitions;
- boundary conditions;
- duplicate submit guard;
- stale request/latest-wins semantics;
- error mapping;
- mock provider success/empty/error.

### 17.2. Signal tests

Где возможно, тестируй derivations native executor без браузера. Проверяй не только ожидаемое значение, но и то, что изменение нерелевантного факта не вызывает лишних emissions или побочных действий.

### 17.3. WASM checks

Используй команды, согласованные в текущем \`docs/frontend/LLM.md\`. В частности, проектная инструкция фиксирует:

\`\`\`bash
cargo fmt -p hausweis-spa --check
cargo clippy -p hausweis-spa --all-targets -- -D warnings
cargo clippy -p hausweis-spa --target wasm32-unknown-unknown --lib --test smoke -- -D warnings
cargo check -p hausweis-spa --target wasm32-unknown-unknown
\`\`\`

Не заменяй эти команды произвольными проверками без причины. Browser smoke и CI отмечай как непроверенные, если они не запускались или не завершились.

### 17.4. Тесты должны защищать архитектурные инварианты

Не ограничивайся snapshot/UI tests. Важнее доказать:
- один владелец каждого факта;
- pure decisions;
- отсутствие mirrored derived state;
- ownership/cancellation futures;
- exhaustive transitions;
- корректную route semantics;
- невозможность повторного неидемпотентного submit;
- отсутствие утечки transport errors в UI.

## 18. Пошаговый алгоритм реализации задачи

Перед кодом:

1. Прочитай \`LLM.md\`, этот longread и релевантные архитектурные документы.
2. Выполни git fetch и проверь актуальную базу ветки.
3. Изучи целиком затрагиваемые модули, тесты, Cargo manifests и call sites.
4. Определи facts, decisions, derivations, effects, routes и ownership.
5. Проверь существующие backend contracts, если задача связана с API.
6. Сформулируй краткий план и архитектурные допущения.
7. Если требуется новая зависимость, слой, RPC или исключение — остановись и запроси решение владельца.

Во время реализации:

1. Реализуй pure types, validation и decisions.
2. Добавь unit tests на pure behavior.
3. Реализуй state owner и named transition methods.
4. Добавь signal derivations.
5. Реализуй leaf presentation components.
6. Собери screen и route composition.
7. Добавь thin handlers.
8. Добавь owned async effects и cancellation/deadline.
9. Добавь tests для lifecycle и edge cases.
10. Проверь доступность и design tokens.

Перед сдачей:

1. Проверь diff целиком, включая generated/lock/config files.
2. Запусти релевантные Rust/WASM проверки.
3. Убедись, что нет случайных backend/frontend boundary changes.
4. Укажи, какие проверки прошли, а какие не запускались.
5. Отдельно перечисли архитектурные отклонения, если они согласованы.
6. Не утверждай, что CI или браузерная проверка прошли без фактического результата.

## 19. Code review: типовые нарушения

| Нарушение | Почему опасно | Правильное направление |
|---|---|---|
| Derived value в отдельном Mutable | Два источника истины | Signal derivation |
| Route в Mutable рядом с URL | Browser history рассинхронизируется | URL → Route signal |
| I/O в map/child_signal | Повторные и недетерминированные side effects | Owned effect |
| spawn_local во view | Future без lifecycle owner | Task slot / element future / deliberate detached task |
| Lock через await | Deadlock/panic/blocked state | Snapshot, await, transition |
| Несколько set в event handler | Логика расползается по view | Один named method |
| disabled как единственная защита submit | Программный вызов обходит UI | Guard внутри command |
| child_signal без dedupe | Лишнее пересоздание DOM | Dedupe по смысловому значению |
| Полный list rerender | Потеря identity и локального состояния | SignalVec + stable IDs |
| Ручной DOM mutation | UI перестаёт быть функцией state | Dominator bindings |
| Backend DTO придуманы в SPA | Contract drift | Generated Protobuf types |
| Mock success показан как реальный | Ложное состояние продукта | Явная mock/demo semantics |
| Retry write без idempotency | Дублирование операции | Проверка результата / idempotency contract |
| Секреты в logs/errors | Утечка credentials/capabilities | Safe error mapping |
| Новый crate без согласования | Рост surface area и lock churn | Использовать существующий стек или запросить решение |

## 20. Definition of Done

Frontend feature считается готовой, если:

- [ ] Изменение соответствует продуктовой задаче и не переопределяет архитектуру.
- [ ] Источники истины определены, mirrored derived state отсутствует.
- [ ] Все state mutations выполняются через явных владельцев и named transitions.
- [ ] Pure decisions тестируются без DOM.
- [ ] Signal combinators не содержат side effects.
- [ ] View декларативен и не содержит бизнес-логики/I/O.
- [ ] Нет обычной imperative DOM manipulation.
- [ ] У каждой future определены owner, lifecycle и cancellation policy.
- [ ] API calls имеют deadline и корректную error semantics.
- [ ] Повторный submit защищён на уровне команды.
- [ ] Route выводится из URL и покрыт round-trip tests.
- [ ] Коллекции используют стабильную идентичность.
- [ ] Backend types и RPC соответствуют существующему Protobuf contract.
- [ ] Mock-only граница не нарушена.
- [ ] Доступность, keyboard focus и responsive behavior учтены.
- [ ] Релевантные fmt, clippy, tests и wasm checks выполнены.
- [ ] В отчёте честно перечислены непроверенные области.

## 21. Что делать при неопределённости

Остановись и задай вопрос владельцу, если:
- неясно, какой документ нормативен;
- для сценария отсутствует backend contract;
- нужно изменить auth/session/token semantics;
- неясна семантика повторной отправки или idempotency;
- требуется новая зависимость;
- нужно добавить исключение из FRP или imperative browser API;
- непонятно, кто владеет async operation;
- решение меняет публичный API, routing model или application architecture;
- текущий код расходится с нормативной инструкцией и исправление затрагивает больше текущей задачи.

Не маскируй неопределённость предположением. Не изобретай удобную семантику и не закрепляй её в коде как будто она уже согласована.

## 22. Краткая памятка для агента

\`\`\`text
1. Read LLM.md first; this file is the extended companion.
2. Follow the project documents and the actual locked crate versions.
3. Facts only in state; derived values only in signals.
4. Pure decisions; no side effects in signal combinators.
5. View builds DOM and binds signals; no business logic or I/O.
6. Event handlers call one named method.
7. Every future has an owner, lifecycle, cancellation and deadline.
8. URL is the only source of route truth.
9. Use SignalVec and stable IDs for dynamic collections.
10. Use generated Protobuf + ConnectRPC; never invent backend contracts.
11. Keep mock-only until the relevant backend contract is ready.
12. Never claim checks that were not actually run.
13. If an architecture decision is missing, ask the owner.
\`\`\`

---

**Связанные документы**
- \`docs/frontend/LLM.md\` — обязательная практическая инструкция и project-specific examples.
- \`docs/frontend/frontend-dominator-frp.md\` — архитектурные FRP constraints.
- \`docs/frontend/spa-foundation.md\` — SPA foundation scope and architecture.
- \`docs/frontend/LLM_HOW_TO_CODE_WITH_RUST-DOMINATOR.md\` — дополнительный справочный материал.
