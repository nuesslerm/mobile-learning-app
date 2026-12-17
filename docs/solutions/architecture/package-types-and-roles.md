---
title: Package types and roles — what each architectural package is, and the one role every type in it plays
date: 2026-12-17
category: architecture
module: repo-root
problem_type: architecture_pattern
component: development_workflow
severity: medium
tags: [architecture, hexagonal, ddd, cqrs, roles, stereotypes, package-types]
applies_when:
  - "adding a type, module or package and deciding where it lives"
  - "reviewing code that reads as a nondescript helper"
  - "writing or changing an architecture check"
related_components: [frontend, service_layer, tooling]
---

# Package types and roles

**Status: proposed 17 Dec 2026, owner review (issue 131, ring audit).** The rings, edges and members of each package type stay as in [`hexagonal-architecture-by-package-type.md`](hexagonal-architecture-by-package-type.md); this doc adds what that one lacks: a definition of each type that decides membership, and a closed list of **roles** (stereotypes, as Spring's `@Service` or jMolecules' `@ValueObject`) so every public type names the one role it plays, and a check can hold it.

## Sources

The vocabulary is not ours; it is the intersection of five established ones, so a reader who knows any of them reads this code.

| Source | What it contributes |
| --- | --- |
| Cockburn, Ports and Adapters (2005; driving/driven 2015) | primary (driving) port = the API the application offers; secondary (driven) port = what it needs; adapters on both sides, ports owned by the application |
| Martin, Clean Architecture (2012) | entities, use cases (interactors), interface adapters (controllers, presenters, gateways), frameworks and drivers; dependencies point inward |
| Evans, Domain-Driven Design | value object, entity, aggregate, domain event, domain service, repository (aggregates only), factory, specification |
| jMolecules (`xmolecules/jmolecules`) | the same roles as types (`Identifier`, `Entity<Aggregate, Id>`, `AggregateRoot`, `Association`), layer and ring markers, CQRS (`@Command`, `@CommandHandler`, `@QueryModel`), verified by ArchUnit rules |
| Spring stereotypes, NestJS building blocks | controller, service, repository, module (composition), guard, pipe, interceptor; `hexser` (Rust) shows the same roles as derives |

Two corrections to the sketch of 16 Dec: a **controller is a driving adapter, not a port** (the primary port is the use case it calls); and lifetimes such as `PlanLanes<'a>` came from borrowed `&'a dyn Port` fields: a handler owns its ports as generic parameters instead.

## Roles

A role is one trait (Rust) or one exported type shape (TypeScript). Each role is allowed in exactly one ring; a public type that plays no role is a finding. The Rust signatures (a sketch that compiles with one test; the crate is not written yet):

```rust
// domain
pub trait ValueObject: Clone + Eq + Debug {}
pub trait Identifier: ValueObject + Hash + Ord {}
pub trait Entity { type Aggregate: AggregateRoot; type Id: Identifier; fn id(&self) -> &Self::Id; }
pub trait AggregateRoot: Entity<Aggregate = Self> + Sized {}
pub struct Association<A: AggregateRoot>(pub A::Id);
pub trait DomainEvent: Clone + Debug {}
pub trait Specification<T> { fn is_satisfied_by(&self, subject: &T) -> bool; /* and, or, not */ }
// application
pub trait Message {}
pub trait Command: Message {}
pub trait Query: Message {}
pub trait Handler<M: Message> { type Output; fn handle(&self, message: M) -> Result<Self::Output, AppError>; }
pub trait Repository<A: AggregateRoot> { fn find(&self, id: &A::Id) -> Result<Option<A>, PortError>; fn save(&self, a: &A) -> Result<(), PortError>; }
pub trait Gateway { type Request; type Response; fn send(&self, r: Self::Request) -> Result<Self::Response, PortError>; }
pub trait EventPublisher<E: DomainEvent> { fn publish(&self, event: E) -> Result<(), PortError>; }
pub trait Clock { fn now(&self) -> SystemTime; }
// driving adapters
pub trait Controller { type Message: Message; type Output; const ROUTE: &'static str;
    fn parse(&self, input: &[String]) -> Result<Self::Message, AppError>;
    fn present(&self, output: Result<Self::Output, AppError>) -> i32; }
pub trait Guard { fn allow(&self, input: &[String]) -> Result<(), AppError>; }
pub struct Intercepted<H, F>(pub H, pub F); // impl Handler<M> by wrapping H
// composition root
impl Module {
    pub fn bind<C, H>(self, controller: C, handler: H) -> Self
    where C: Controller + 'static, H: Handler<C::Message, Output = C::Output> + 'static;
    pub fn dispatch(&self, route: &str, input: &[String]) -> Option<i32>;
}
```

| Ring | Role | Definition | Rust | TypeScript |
| --- | --- | --- | --- | --- |
| domain | value object | equal by value, immutable, valid by construction | `ValueObject` (`Clone + Eq`), built with `TryFrom` | `readonly` branded type plus `parseX(raw): Result<X>` |
| domain | identifier | the typed id of one aggregate; ids of two aggregates cannot be mixed | `Identifier: ValueObject + Hash + Ord` | branded string |
| domain | entity | equal by identity, belongs to one aggregate | `Entity { type Aggregate; type Id; fn id() }` | type with `id` of a branded id |
| domain | aggregate root | the consistency boundary; the only thing a repository loads and saves; refers to another aggregate by id only (`Association<A>`) | `AggregateRoot: Entity<Aggregate = Self>` | type plus pure functions that return a new one |
| domain | domain event | a fact that happened, past tense, immutable | `DomainEvent` | `readonly` type with a `kind` literal |
| domain | specification | a business rule or guard over one subject; composes with and, or, not | `Specification<T>` | `(subject) => boolean` named `isX` |
| domain | domain service | a pure function over several values or aggregates that belongs to none | free `pub fn` in `domain/` (no trait) | exported pure function |
| application | command, query | a message: an intent to change state (imperative name), or a question that changes nothing | `Command: Message`, `Query: Message` | `type` with a `kind` literal |
| application | handler (use case) | the one use case of one message; orchestrates domain and ports; the primary port | `Handler<M> { type Output; fn handle(&self, M) }` | `(deps) => (message) => Promise<Output>`; a hook in `state/` |
| application | repository (driven port) | stores and loads one aggregate, in domain words | `Repository<A: AggregateRoot>` | `interface XRepository` |
| application | gateway (driven port) | a request to a system we do not own | `Gateway { Request, Response }` | `interface XGateway` |
| application | publisher, clock (driven ports) | hands events on; gives the time so the core never reads it | `EventPublisher<E>`, `Clock` | `interface`, injected |
| driving adapter | controller | turns outside input (argv, HTTP, WebSocket, a route, a screen event) into one message, calls one handler, presents the result; makes no decision | `Controller { Message, Output, ROUTE, parse, present }` | route module, screen component |
| driving adapter | guard | a precondition on the input before any handler runs (authorization, an allow-list) | `Guard` | route guard |
| driving adapter | interceptor | wraps a handler with a cross-cutting concern (timing, a log line) without changing its contract | `Intercepted<H, F>: Handler<M>` | higher-order function |
| driven adapter | adapter | implements one driven port over one technology, named for both (`PgCostRepository`, `NxGraphGateway`) | `impl Repository<…> for X`, `impl Gateway for X` | factory `createXRepository(cfg)` |
| driven adapter | mapper | converts between a technology's model (a SeaORM row, a JSON payload) and a domain type | `From`/`TryFrom` impls in `infrastructure/` | `toDomain`, `toWire` |
| driven adapter | driver | a client of one technology with that technology's own API (cdp, http, tailnet); no port of ours; adapters wrap it | plain types in an `infrastructure` crate | plain module in `adapters/` |
| composition root | module | the one place that names concrete types: reads configuration once, builds adapters, binds each controller to the handler of its message | `Module::bind(controller, handler)` (the compiler checks message and output match) | `di/` container, `app/` |
| testing | double, contract test, builder | a fake of one driven port; one generic test per port run against the adapter and the double; test data builders | `testing` feature; `fn repository_contract<R: Repository<A>>(r)` | `testing/` |

`Module` is wiring in plain code, not a DI framework: no reflection, no runtime lookup by type, so the rule "No DI framework" in the architecture doc stands.

## Package types

Each type is defined by what the package **is**; the test in the third column decides membership. The rings are the existing ones; the roles column lists which roles each ring may hold.

| Type | Definition | It is this type when | Rings and their roles | Never holds |
| --- | --- | --- | --- | --- |
| `rust-service` | a deployed, long-running Rust process that serves a network API | it listens on a port and is deployed | core crate: `domain` (value objects, entities, aggregates, events, specifications, domain services), `application` (messages, handlers, driven ports), `testing` (doubles, contract tests); binary crate: `api` (controllers, guards, interceptors), `infrastructure` (adapters, mappers), `bin` (module) | a handler in `api`, I/O in the core crate |
| `rust-cli` | a short-lived Rust process run by a person, CI or an agent through `wf`: arguments in, one JSON object and an exit code out | it is a `wf` verb family | **proposed: the same hexagon as a service with argv as the driving technology**: `domain`, `application` (handlers, ports; today missing, so verbs sit in `infrastructure`), `api` (one controller per verb; the `COMMANDS` table becomes the module's binding), `infrastructure` (adapters: `nx`, `gh`, Postgres, files), `bin` (module), `testing` | logic in a controller, a verb that is not bound in the module |
| `rust-lib` | a crate no process runs alone, consumed by other crates | it has no `bin/` and no deploy | one of four kinds, by ring subset: **kernel** (`domain` only: value objects and messages shared across a seam, e.g. `agent-api-*`, `exec-*`), **capability** (`application` only: handlers and ports, e.g. `rca-group-*`), **driver** (`infrastructure` only: a technology client, e.g. cdp, http, telemetry), **testkit** (`testing` only) | an adapter of a port it does not own: a driver exposes the technology's API and the consumer's adapter wraps it |
| `db-package` | the one owner of one database: its schema, migrations and record types, in Rust and TypeScript | it holds the migrations of a database | `domain` (record value objects), `application` (repository ports, queries), `infrastructure` (SeaORM entities, migrations, the repository adapters, mappers; `exclusiveTo` already), `testing`; the `ts/` side is a `db-ts` | a second package migrating the same database |
| `db-ts` | the TypeScript mirror of a `db-package`'s records | it is the `ts/` side of a `db-package` | `schema` (Zod schemas from the ts-rs bindings), `testing` | a function with a decision |
| `ts-feature` | one user-facing capability of the app, a vertical slice from screen to data | it owns a screen or flow and a route | `domain` (value objects, entities, specifications, domain services, and the ports as `interface`s: a feature's `state/` may not be imported by an adapter, so ports sit inward), `data` (driven adapters, mappers), `state` (handlers: hooks and stores), `ui` (controllers: screens and components that call one hook each, presenters), `di` (module), `routes` (route modules and guards), `testing`; a **presentation feature** has only `state`, `ui`, `routes`, `testing` | an import of another feature, `data/` from `ui/` |
| `ts-lib` | shared TypeScript consumed by features or the app | features import it, it imports no feature | kinds by ring subset: **kernel** (`core`: types, contracts), **component library** (`core` and `ui`: the design system), **port library** (`ports`, `core`, `adapters`: e.g. logging, the skins), **driver** (`adapters` only), **harness** (`adapters`: the flow-test harness) | app state, a route |
| `ts-tool` | a standalone TypeScript program with its own entry point (dev tooling, a harness runner) | it is run directly, not imported by the app | `core` (handlers and pure logic), `adapters` (driven adapters), `ui` (pages only), `testing`; the entry file is the module | logic in the entry file |
| `ts-app` | the composition shell: routes and platform shims, no feature logic | it is `frontend/mla-tamagui` | `app` (expo-router routes, each a one-line re-export of a feature's `routes/*`, and the root module), `lib` (platform shims that wire library ports) | a component, a hook with a decision |
| `config` | declarative files with no decision | nothing in it branches | none | code |

## Enforcement (target)

1. **Role names are exclusive to their ring**: each role trait gets an entry in `ringContent.exclusiveTo` of `clis/pipeline/data/package-types.json`, the mechanism that already keeps SeaORM's `DeriveEntityModel` in `infrastructure`. `impl Handler<…>` outside `application/`, or `impl Controller` outside `api/`, fails `wf check --layout`.
2. **Every public type plays one role**: a new `wf check --layout` pass (ast-grep, in `clis/arch-rules`) finds each `pub struct`, `pub enum` and `pub trait` of a ring file and requires an impl of one role of that ring, or for a domain service a free `pub fn` only. A type that plays none is a finding with the file and the ring's role list.
3. **Every driven port has an adapter and a double**, and the double passes the port's contract test.
4. **Every controller is bound**: a `Controller` with no `Module::bind` is a finding; the dispatcher is built from the module, so a verb that is not bound does not exist.
5. TypeScript holds the same roles through types (`XRepository` interfaces in `domain/`, factories in `data/`) and the existing dependency-cruiser and ast-grep rules; no runtime framework.

The role crate is one small `rust-lib` of our own (the sketch above, about 120 lines, no procedural macros), not `hexser` or a port of jMolecules: the roles are traits the compiler already checks, and a dependency would add proc-macros for names we can write.

## Migration

`clis/pipeline` first, as issue 131's ring audit says: add `application/` and `api/`, move the lane slice (lanes and shard counting as domain, `ci plan` verbs as controllers bound to handlers, the `nx graph` call and the Postgres reads as adapters), then the remaining files by role. The other `rust-cli` crates follow once the checks hold for `pipeline`; `rust-cli`'s ring list in `package-types.json` changes with the first crate that adds `application/` and `api/`.
