# DigiTFactory.Rust.Libraries

Библиотеки тактических DDD-паттернов, Event Sourcing и CEQRS для **Rust**.
Прямой порт проверенных абстракций [`DigiTFactory.Libraries`][dtf-net] (.NET)
на безопасную, асинхронную типовую систему Rust.

Референс-реализация использующего библиотеки микросервиса — **[Chat.Rust]**.

[dtf-net]: https://github.com/Ekstrem/DigiTFactory.Libraries
[Chat.Rust]: https://github.com/Ekstrem/Chat.Rust

## Крейты

### Ядро

| Крейт | Описание | Статус |
|-------|----------|--------|
| `dtf-seedworks` | Тактические паттерны: `BoundedContext`, `ValueObject`, `AnemicModel`, `AggregateOperation<T>::Commit`, `AggregateResult`, `DomainEventData`, `BusinessOperationData`, монады | ✅ |
| `dtf-seedworks-derive` | Compile-time макросы: `#[derive(BoundedContext)]`, `#[derive(ValueObject)]`, `#[derive(AnemicModel)]`, `#[derive(AggregateRoot)]`, `#[derive(ReadModel)]` | ✅ |

### Event Bus

| Крейт | Реализует | Описание | Статус |
|-------|----------|----------|--------|
| `dtf-eventbus-core` | — | Общий .NET-совместимый wire-конверт для Kafka и Postgres Outbox | ✅ |
| `dtf-eventbus-inmemory` | `EventBusProducer`, `EventBusConsumer` | Durable-first async dispatch: durable-хендлеры await-ятся последовательно, projection-хендлеры spawn-ятся после успеха; `wait_for_idle` для graceful shutdown | ✅ |
| `dtf-eventbus-kafka` | `EventBusProducer`, `EventBusConsumer` | Чистый Rust `rskafka`: per-partition produce/fetch, durable→commit→projection, статическое назначение партиций, `KafkaOffsetStore` | ⚠️ experimental |
| `dtf-eventbus-postgres` | `EventBusProducer`, `EventBusConsumer` | Транзакционный Outbox: `publish_in_transaction`, `FOR UPDATE SKIP LOCKED`, durable-хендлеры → `processed_at` → projection-хендлеры; повторная доставка при ошибках | ✅ |

### Event Store

| Крейт | Хранилище | Описание | Статус |
|-------|----------|----------|--------|
| `dtf-commandrepo-core` | — | Storage-neutral `DomainEventEntry`, `EventRecordStore`, `EventStreamRehydrator` и full-replay `EventSourcedAnemicModelRepository` | ✅ |
| `dtf-commandrepo-postgres` | PostgreSQL | Event Store: advisory lock, optimistic concurrency, correlation-token идемпотентность, Full Event Sourcing replay, bounded-context Rebuild через keyset-пагинацию | ✅ |
| `dtf-commandrepo-mongo` | MongoDB | Event Store: unique `(Id, Version)` + `CorrelationToken` + partial `(Id, ActedOnVersion)`, с optimistic fence; legacy .NET-документы читаются | ⚠️ experimental |

### Read Store

| Крейт | Хранилище | Описание | Статус |
|-------|----------|----------|--------|
| `dtf-readrepo-postgres` | PostgreSQL | Read-репозиторий: context-owned `PostgresReadModelMapper`, `PostgresReadRepositoryUnified` | ✅ |
| `dtf-readrepo-redis` | Redis | Read-репозиторий: multiplexed async connection, context-owned `RedisReadModelCodec`, TTL через `SET … PX` | ⚠️ experimental |
| `dtf-readrepo-scylla` | ScyllaDB | Read-репозиторий: `Arc<Session>`, context-owned `ScyllaReadModelMapper`, контекст владеет CQL | ⚠️ experimental |

### Инструментарий

| Крейт | Описание | Статус |
|-------|----------|--------|
| `dtf-crosscutting` | Health checks 200/503, async retry/backoff/jitter, общий HTTP-клиент, парсинг `DeploymentProfile` | ✅ |
| `dtf-dal` | Контракты `Transaction`, `UnitOfWork` и `paginate` | ✅ |
| `dtf-testing` | `CoverageManifest` для QG-702 и поведенческие assertions: `verify_rebuild_equivalence`, `verify_projection_idempotency` | ✅ |

## Быстрый старт

Все крейты находятся в монорепозитории [Chat.Rust] и пока **не опубликованы**
на crates.io. Используйте local-path зависимости с зафиксированной ревизией:

```toml
[dependencies]
dtf-seedworks = { git = "https://github.com/Ekstrem/Chat.Rust", rev = "fa1d494" }
```

Или при совместной разработке — локальный путь:

```toml
dtf-seedworks = { path = "../Chat.Rust/crates/dtf-seedworks" }
```

`dtf-seedworks` реэкспортирует derive-макросы; явная зависимость на
`dtf-seedworks-derive` не нужна.

Domain зависит **только** от `dtf-seedworks`, `serde` и `uuid` — без HTTP, БД
или конкретного event bus.

## Ключевые концепты (Rust)

### BoundedContext (derive)

```rust
#[derive(Debug, BoundedContext)]
#[bounded_context(name = "Orders", version = 1)]
pub enum Orders {}
```

### AggregateOperation — fluent builder

```rust
AggregateOperation::<Orders>::commit(&aggregate, candidate)
    .validate_command::<DisplayNameRequired>()
    .validate_state::<OrderStateConsistent>()
    .to_aggregate_result()
```

Две стадии валидации, terminal обязателен. `Exception`-результат **не имеет**
события; используй `try_event()`, а не паникующий `event()`.

### Durable-first dispatch

```rust
#[async_trait]
impl AsyncDomainEventHandler<Orders> for OrdersEventStoreHandler {
    fn role(&self) -> EventHandlerRole { EventHandlerRole::Durable }
    // …
}
```

`publish()` await-ит durable-хендлеры последовательно по порядку подписки.
Projection-хендлеры spawn-ятся только после успеха durable-хендлеров. Completion
команды означает durable publish, не завершение read-проекций.

### Rebuild: incremental == clean

Обязательная проверка для каждой проекции:

```rust
dtf_testing::verify_rebuild_equivalence(
    async { queries.recent(0, 200, None).await.unwrap() },
    async { store.rebuild().await.unwrap(); queries.recent(0, 200, None).await.unwrap() },
).await.unwrap();
```

## Сериализация Value Objects

Единый контракт `JsonEnvelopeValueObjectSerializer`:

- PostgreSQL Event Store: `[{key, type, payload}]` со стабильными алиасами.
- Kafka/Outbox: плоский camelCase DTO с `changedValueObjectsJson` — **строкой**,
  содержащей raw dictionary JSON.

Стабильные алиасы регистрируются в `ValueObjectTypeRegistry`. Неизвестные
дискриминаторы — ошибка. Для raw-dictionary формата ключи регистрируются явно
через `register_at`.

## .NET совместимость

- Оба формата VO (envelope-array и raw-dictionary) совместимы с существующими
  .NET Event Store, Kafka и Postgres Outbox.
- Rust→.NET и .NET→Rust envelope probes проходят локально (см. `compat/` в
  Chat.Rust).
- `DomainEventEntry.to_event` восстанавливает `reason` как пустую строку:
  acted-on version и reason не хранятся в .NET Event Store-строке. Это заложено
  в контракте.

## Проверка

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

PostgreSQL-тесты запускаются явно с `--ignored`; отсутствующая БД — FAIL:

```bash
env DTF_TEST_POSTGRES=postgres://localhost:5432/postgres?sslmode=disable \
  cargo test -p dtf-commandrepo-postgres --test postgres -- --ignored
```

Аналогичные переменные окружения: `DTF_TEST_KAFKA`, `DTF_TEST_REDIS`,
`DTF_TEST_SCYLLA`, `DTF_TEST_MONGO`. Без них тесты компилируются, но
помечены `#[ignore]`.

## Минимальный рабочий пример

Полный иллюстративный микросервис с одним агрегатом, инвариантом, командой
и unit-тестами — см. smoke-тест `edm-rust`, генерируемый из [навыка][edm-rust-skill].

[edm-rust-skill]: https://github.com/Ekstrem/emd-skills/releases/latest

## Лицензия

[MIT](LICENSE) &copy; Evgenei Voitov