# Construction Requirements Traceability Model v0.1

**Статус:** проектная модель данных и governance для подготовки Latvia pilot; не является юридическим заключением или каталогом действующих требований.  
**Юрисдикция:** Латвийская Республика.  
**Область:** новое строительство частного индивидуального дома в рамках пилотного профиля; фактическая применимость определяется отдельно для каждого проекта.  
**Связанные документы:** [Latvian Compliance Source Register v0.1](latvian-compliance-source-register-v0.1.md), [Construction Stage Catalogue](construction-stage-catalogue.md), [Stage Risk Matrix v1](stage-risk-matrix-v1.md), [Pilot House Profile v0.1](pilot-house-profile-v0.1.md), [Pilot Checkpoint & Evidence Matrix v0.1](pilot-checkpoint-evidence-matrix-v0.1.md).

> Важное ограничение: эта модель описывает, как хранить, проверять и связывать требования. Она не устанавливает, какие конкретно нормы применимы к дому. Нельзя активировать нормативное требование на основании одного AI-извлечения или непроверенной ссылки.

## 1. Цель и базовый принцип

Каждое правило, влияющее на контроль строительства, должно быть прослеживаемо от авторитетного источника до конкретного решения по конкретному объекту. Система должна отвечать:

- из какого источника и какой редакции получено требование;
- на какое точное положение первоисточника оно ссылается;
- почему требование применимо или неприменимо к конкретному проекту;
- кто и в какой компетенции подтвердил интерпретацию и применимость;
- какие версии checkpoint, evidence policy и ruleset реализуют требование;
- какие проверки, замечания и решения были приняты на его основании;
- что изменилось после обновления источника, проекта или правила.

Отсутствие связи или неизвестная применимость — это состояние неопределённости, а не доказательство отсутствия обязанности.

## 2. Сущности и границы ответственности

| Сущность | Назначение | Ключевые данные |
|---|---|---|
| Source | Нормативный/официальный источник или иной контролируемый документ | source_id, publisher, jurisdiction, canonical_uri, source_type |
| Source Edition | Конкретная редакция источника | edition_id, source_id, identifier, publication/effective dates, retrieval time, snapshot/hash |
| Provision | Точное структурное положение редакции источника | provision_id, edition_id, article/section/paragraph, original-language text reference |
| Requirement | Нормализованное утверждение о требовании | requirement_id, statement, domain, source provision refs, lifecycle |
| Applicability Assessment | Решение о применимости требования к проекту/работе | project_id, outcome, facts, rationale, reviewer, decision date |
| Project Rule | Проектная интерпретация или ограничение, утверждённое для объекта | rule_id/version, baseline refs, owner, approval |
| Checkpoint Binding | Связь требования/правила с checkpoint template и instance | checkpoint ref/version, trigger, gate semantics |
| Evidence Policy | Требуемые доказательства и допустимые методы подтверждения | evidence types, provenance, method, reviewer constraints |
| Review / Finding | Проверка, наблюдение, несоответствие или abstention | evidence refs, result, reviewer/AI provenance |
| Decision | Формальное или платформенное решение в пределах полномочий | decision type, actor, authority basis, scope, timestamp |
| Traceability Event | Неизменяемая запись о создании/изменении/проверке связи | actor, action, before/after refs, reason, timestamp |

Не смешивать:
- текст закона и его продуктовый пересказ;
- юридическое требование и проектное/договорное условие;
- checkpoint template и экземпляр checkpoint конкретного проекта;
- AI observation и экспертное/официальное решение;
- платформенный статус и юридический статус строительной процедуры.

## 3. Источники и редакции

### 3.1 Типы источников

У каждого Source должен быть source_type, например:
- PRIMARY_LEGISLATION — официальный текст нормативного акта;
- OFFICIAL_GUIDANCE — официальное разъяснение/информация компетентного органа;
- PERMIT_OR_AUTHORITY_DECISION — būvatļauja, условия, решение или иной документ по объекту;
- MUNICIPAL_PLANNING — применимые территориальные/муниципальные условия;
- APPROVED_PROJECT_DOCUMENT — утверждённая проектная документация;
- STANDARD — стандарт, включая случаи лицензированного доступа;
- MANUFACTURER_DOCUMENT — декларация, инструкция или техническая документация производителя;
- CONTRACTUAL_DOCUMENT — договорное условие или согласованная спецификация.

Тип источника не равен уровню юридической силы. Для каждого проекта должен быть определён порядок проверки применимости и разрешения конфликтов компетентным специалистом.

### 3.2 Source Edition — обязательные поля

Сохранять:
- официальный идентификатор акта/документа и издателя;
- canonical URI и дату/время получения;
- дату публикации, вступления в силу, прекращения действия и известные переходные положения;
- статус редакции: CURRENT, FUTURE, SUPERSEDED, WITHDRAWN или UNKNOWN;
- точную редакцию/консолидированный текст, использованный reviewer;
- snapshot или допустимую архивную копию, криптографический hash и метод получения;
- язык оригинала; перевод и AI summary — отдельные производные материалы;
- проверившего источник, дату проверки и результат.

Ссылка на текущую страницу без сохранённой идентичности редакции недостаточна для воспроизводимости исторического решения. Если хранение полного snapshot ограничено лицензией/правом, сохранять допустимый идентификатор редакции, точную ссылку на положение, hash доступного артефакта и процедуру повторного доступа; не копировать защищённый текст без правового основания.

### 3.3 Provision — точная ссылка

Provision должен указывать на конкретную Source Edition и структурный адрес: статья, часть, пункт, подпункт, приложение, таблица или иной устойчивый locator. Хранить оригинальный текстовый фрагмент или ссылку на него в пределах разрешённого использования, язык, locator и hash/идентификатор извлечения.

AI может предложить locator и извлечённый фрагмент. До ручной проверки по официальному тексту Provision не может быть использован для активного правила.

## 4. Requirement lifecycle

Единый жизненный цикл требования:

1. DISCOVERED — кандидат обнаружен, источник ещё не подтверждён.
2. SOURCE_VERIFIED — источник и конкретная редакция проверены.
3. APPLICABILITY_REVIEW — оценивается применимость и смысл для области продукта.
4. DRAFTED — сформулировано нормализованное требование с точными Provision refs.
5. EXPERT_APPROVED — содержание и область действия утверждены компетентным reviewer.
6. ACTIVE — разрешено использовать в ruleset/checkpoints в определённом scope и периоде.
7. SUPERSEDED — заменено новой версией/требованием; история сохраняется.
8. WITHDRAWN — отозвано с документированным основанием.

Переходы SOURCE_VERIFIED → DRAFTED → EXPERT_APPROVED → ACTIVE требуют аудируемых действий. DISCOVERED, SOURCE_VERIFIED или DRAFTED не дают системе права блокировать/разрешать работу как будто требование уже утверждено, кроме безопасного состояния REVIEW_REQUIRED при существенной неопределённости.

### 4.1 Версии требования

Requirement имеет стабильный logical ID и неизменяемые версии. Новая редакция источника, новая интерпретация или изменение scope создают новую версию, а не переписывают историческую запись. Версия фиксирует:
- statement на русском/латышском или ином рабочем языке и ссылку на оригинал;
- точные provision refs;
- scope и исключения;
- effective_from / effective_until;
- rationale и known limitations;
- author, reviewer, approval record;
- предыдущую/следующую версии и причину изменения.

## 5. Applicability Assessment

Применимость оценивается отдельно для проекта и, когда нужно, для этапа, работы, системы или конкретного checkpoint.

Допустимые outcomes:
- APPLICABLE — подтверждено, что требование относится к указанному scope;
- NOT_APPLICABLE — компетентный reviewer подтвердил неприменимость с обоснованием;
- CONDITIONAL — применимость зависит от явно описанного условия; условие должно быть разрешено до активации соответствующего workflow;
- UNRESOLVED — фактов или компетенции недостаточно.

Каждая оценка включает:
- project_id и immutable project baseline/version;
- requirement_id/version и source edition;
- scope (building, stage, work package, system, checkpoint);
- факты проекта, на которых основан вывод, с refs на документы;
- outcome, rationale и условия/исключения;
- reviewer identity, declared qualification/authorization scope и conflict-of-interest check;
- timestamp, effective period и approval evidence.

Правила безопасности:
- UNRESOLVED никогда не преобразуется автоматически в NOT_APPLICABLE.
- Отсутствие данных не является отрицательным фактом.
- CONDITIONAL требует явного условия и владельца его разрешения; до разрешения система удерживает затронутый процесс в REVIEW_REQUIRED/ON_HOLD, если риск или обязательность этого требуют.
- AI может подготовить draft assessment и список недостающих фактов, но не утверждает юридическую применимость.
- Пересмотр assessment не переписывает предыдущий результат; создаётся новая версия с причиной.

## 6. Traceability chain

Каноническая цепочка:

**Source → Source Edition → Provision → Requirement Version → Applicability Assessment → Project Rule / Ruleset Version → Checkpoint Template Version → Checkpoint Instance → Evidence → Review / Finding → Authorized Decision → House Passport Event.**

Не каждая цепочка обязана содержать все промежуточные типы: например, проектное условие может ссылаться на approved project document без нормативного Requirement. Но каждое решение должно иметь явное основание и не должно ссылаться на несуществующую/непроверенную версию.

Для каждого ребра сохранять:
- from_ref / to_ref и тип связи;
- effective scope и временной интервал;
- created_by, created_at, reason;
- approval status и approver, если требуется;
- supersedes / superseded_by;
- provenance и audit event.

House Passport хранит ссылки и события происхождения, а не превращается в копию нормативного реестра. Экспорт должен сохранять устойчивые идентификаторы, версии и читаемое описание основания.

## 7. Проектные правила и checkpoint bindings

Project Rule — это утверждённая для объекта операционная интерпретация требований и проектных решений. Она не должна маскироваться под цитату закона.

Каждое правило содержит:
- rule_id и immutable version;
- тип: LEGAL_DERIVED, PERMIT_CONDITION, APPROVED_DESIGN, CONTRACTUAL или PLATFORM_POLICY;
- исходные Requirement/Provision или документальные refs;
- project baseline version и scope;
- проверяемое условие, метод, tolerance/threshold только если он прямо задан авторитетным основанием;
- checkpoint binding, evidence policy, risk/escalation policy;
- ограничения автоматизации и обязательные reviewer roles;
- approval record и effective interval.

Checkpoint template ссылается на версии правил. Экземпляр checkpoint фиксирует версии, действовавшие при создании/прохождении. Изменение template или rule не меняет задним числом уже закрытые экземпляры.

Платформенная политика (например, требование дополнительного фото) маркируется PLATFORM_POLICY и не представляется как statutory obligation.

## 8. Разрешение конфликтов и изменение baseline

При расхождении источников система не выбирает автоматически «самый строгий» текст и не делает вывод о юридическом приоритете. Она:
1. фиксирует все conflicting refs и версии;
2. проверяет юрисдикцию, effective dates, scope и статус документов;
3. определяет, требуется ли официальное разъяснение или профессиональная/юридическая оценка;
4. направляет вопрос назначенному компетентному reviewer;
5. сохраняет rationale и принятое решение, включая отклонённые альтернативы.

Обновление нормативного источника или project baseline запускает impact assessment:
- какие Requirement Versions затронуты;
- какие applicability assessments нужно пересмотреть;
- какие project rules, checkpoint templates/instances и открытые findings зависят от них;
- какие будущие работы требуют повторной проверки;
- какие исторические решения остаются действительными на основании прежней редакции и временного scope.

Нельзя автоматически ретроактивно менять решение. Юридический эффект переходных положений и даты применения оценивается человеком.

## 9. Компетенции, независимость и решения

Reviewer profile должен хранить проверенные квалификационные/авторизационные сведения, область компетенции, срок действия подтверждения, источник проверки и конфликт интересов. Название роли само по себе не доказывает право подписывать конкретный акт или принимать конкретное решение.

Decision record включает:
- decision_type и объект решения;
- actor и подтверждённую роль/компетенцию;
- authority_basis (закон, назначение, договор, delegated scope или platform workflow);
- связанные requirement/rule/checkpoint/evidence refs;
- решение, обоснование, ограничения и дату;
- подпись/внешний документ, если применимо;
- audit trail и последующие исправления/оспаривания.

Платформенное подтверждение hAusWeis не подменяет подпись, акт, разрешение или решение государственного органа.

## 10. AI governance

AI допускается использовать для:
- обнаружения кандидатов источников и provision locators;
- OCR/извлечения текста и подготовки черновых summaries;
- предложения candidate Requirement и traceability links;
- поиска противоречий, устаревших редакций и пробелов в evidence;
- impact analysis при изменении source/project version;
- подготовки вопросов reviewer и краткого объяснения уже утверждённого правила.

AI запрещено самостоятельно:
- переводить Requirement в EXPERT_APPROVED или ACTIVE;
- утверждать юридическую применимость/неприменимость;
- выбирать юридический приоритет конфликтующих источников;
- создавать обязательный threshold/tolerance без основания;
- выпускать Hold Point или statutory gate;
- выдавать платформенное/AI решение за официальное или профессиональное заключение.

Каждый AI output хранит model/version, prompt/policy version, source refs, timestamp, confidence/uncertainty и reviewer disposition. AI output — производная запись; оригинальные документы и reviewer decisions остаются отдельными.

## 11. Минимальные acceptance и test cases

До использования ruleset в пилоте проверить:

1. Source URL доступен, но редакция/дата действия неизвестна — правило не активируется.
2. Source Edition superseded — историческая проверка воспроизводится на старой версии, новые проверки используют актуальную после review.
3. Provision locator указывает на неверный пункт — экспертная проверка блокирует activation.
4. Requirement применим только при условии — CONDITIONAL не становится ACTIVE без разрешения условия.
5. Недостаточно фактов проекта — UNRESOLVED, не NOT_APPLICABLE.
6. AI предлагает правдоподобный, но ошибочный перевод/summary — original-language source и reviewer override сохраняются.
7. Два источника конфликтуют — создаётся conflict case, автоматический выбор отсутствует.
8. Изменён project baseline — затронутые правила и будущие checkpoints попадают в impact review.
9. Rule version superseded — закрытый checkpoint сохраняет прежнюю версию и решение.
10. Reviewer credential истёк или scope не совпадает — решение не принимается как authorized.
11. Contractor является исполнителем и пытается провести независимую проверку — conflict/segregation policy срабатывает.
12. Hold Point без authorized release — зависимая работа остаётся заблокированной независимо от AI score или timeout.
13. Passport export — сохраняет source/provision/rule versions, evidence provenance и decision history.
14. Повторная доставка события — не создаёт дубликатов assessment, approval или Passport event.
15. Requirement withdrawn — активные будущие процессы получают impact review, исторические события не удаляются.

## 12. Governance и готовность к пилоту

До пилота назначить владельцев:
- source register owner — полнота и мониторинг источников;
- legal/compliance reviewer — правовая интерпретация и applicability;
- domain expert — техническое содержание по structural, fire, envelope, MEP и иным областям;
- product owner — platform policy и checkpoint UX/workflow;
- data governance owner — retention, access, provenance и audit;
- AI governance owner — модели, ограничения, evaluation и abstention.

Для каждого активного Requirement/Rule должны быть определены review cadence и триггеры внепланового пересмотра (изменение законодательства, permit, проекта, технологии, материала, scope или обнаруженная ошибка).

**Pilot gate:** в пилот допускаются только ограниченные, версионированные rulesets с проверенными источниками, точными provisions, утверждённой применимостью, компетентными reviewers, тестами и понятным audit trail. Пока этого нет, продукт работает на шаблонах и синтетических данных; AI не делает юридических выводов.
