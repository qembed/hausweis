# ADR-0022: House Passport Service and customer-owned passport aggregate

- **Статус:** Принято
- **Дата:** 2026-12-12
- **Область:** House Passport, Identity, Access Control, Protobuf contracts, NATS events

## Контекст

ADR-0021 закрепляет, что клиент — физическое лицо, которое самостоятельно создаёт и контролирует паспорт дома. Организации — исполнители услуг. Нужна отдельная граница владения данными для паспорта, не смешанная с Organization, Project, Offers или ACL.

## Решение

1. **House Passport — самостоятельный deployable и владелец своей PostgreSQL БД.** Он хранит идентичность паспорта, владельца-человека, основные клиентские метаданные, статус, текущую стадию жизненного цикла, версию агрегата и transactional outbox.
2. **Владелец определяется только из проверенного auth context.** CreatePassportRequest не содержит owner_user_id, actor_user_id или organization_id. Сервис берёт пользователя из подтверждённого JWT actor context. Нельзя доверять идентификаторам субъекта, присланным в теле запроса.
3. **Создание доступно любому активному клиентскому User.** Не требуется организация, membership, приглашение или предварительный выбор исполнителя.
4. **Организация не является владельцем паспорта.** Организационное членство не даёт прав на паспорт. Исполнительский доступ — отдельное делегирование через Access Control с паспортным scope и минимальными permissions.
5. **House Passport не реализует собственную ACL.** Для owner access проверяется owner_user_id; для delegated access используется Access Control. Решение и проверка прав должны выполняться до чтения/изменения данных, чтобы исключить IDOR.
6. **Offers не выдают доступ.** Предложение организации — отдельный доменный объект будущего Offers/Procurement контекста. Отправка предложения не раскрывает закрытые поля паспорта и не создаёт role binding.
7. **Удаление не является обычной операцией.** MVP предоставляет архивирование с сохранением истории. Hard delete не используется для паспорта, у которого есть события или связанные ресурсы.
8. **Изменения версионируются.** version увеличивается при каждой команде изменения; expected_version обеспечивает optimistic concurrency. Значимые изменения записываются в Protobuf outbox в той же транзакции.
9. **Межсервисные связи — UUID без cross-database foreign keys.** owner_user_id ссылается на Identity по стабильному UUID, но не создаёт SQL FK между БД.

## MVP контракт

HousePassportService:
- CreatePassport: создаёт паспорт в стадии PLANNING, статус ACTIVE, owner берётся из auth context.
- GetPassport: чтение владельцем или субъектом с делегированным правом.
- ListMyPassports: список паспортов текущего пользователя, cursor pagination.
- UpdatePassport: редактирование клиентских метаданных через FieldMask и expected_version.
- ArchivePassport: мягкое архивирование с optimistic concurrency.

Первичные поля паспорта: display_name, необязательные country_code (ISO 3166-1 alpha-2) и location_description. Кадастровые сведения, координаты участка, версии проекта, документы, участники, предложения и строительные этапы остаются во владении соответствующих доменных сервисов и связываются с паспортом по UUID.

## Безопасность

- Общий runtime уже проверяет JWT и помещает VerifiedActorContext в Axum request extensions; ConnectRPC переносит request extensions в RequestContext. Handler получает subject через ctx.extensions().get::<VerifiedActorContext>() и обязан отклонять запрос без этого контекста.
- Никогда не принимать owner ID из тела запроса.
- Возвращать одинаковый not-found результат для отсутствующего паспорта и паспорта, к которому нет доступа, чтобы не раскрывать существование чужих паспортов.
- Проверять owner/delegated permissions на каждом read/write; проверка только в UI или на NGINX запрещена.
- Проверять update mask по allowlist полей; запретить изменение owner, status, lifecycle stage и version через обычный Update.
- Outbox event payload хранится в Protobuf bytes и публикуется отдельным publisher worker; бизнес-изменение и запись outbox атомарны.

## Последствия

- Клиент может создать первый паспорт сразу после регистрации/активации аккаунта.
- House Passport не зависит от Organization Service и не требует создания организации.
- Access Control остаётся отдельным источником delegated permissions.
- Следующие вертикальные срезы: заполнение паспорта участком и проектом; затем поиск исполнителей, Offers и явное делегирование доступа.
- Реализация handler должна использовать уже существующий VerifiedActorContext из ctx.extensions(); owner/actor IDs в protobuf request запрещены.
