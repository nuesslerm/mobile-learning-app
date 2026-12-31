---
title: Clean architecture — the six layers, the roles each one holds, the type of every role in each language, and the folder tree of every package type
date: 2026-12-17
category: architecture
module: repo-root
problem_type: architecture_pattern
component: development_workflow
severity: medium
tags: [architecture, clean-architecture, hexagonal, ddd, cqrs, roles, layers, package-types, migration]
applies_when:
  - "adding a type, file, module or package and deciding where it lives"
  - "moving a package to the layer names of 17 Dec 2026"
  - "writing or changing an architecture check"
  - "reviewing code that reads as a nondescript helper"
related_components: [frontend, service_layer, tooling, testing_framework]
---

# Clean architecture

**Status.** Layer names decided by the owner on 17 Dec 2026. Roles proposed on 17 Dec 2026 (issue 131, ring audit). This is the one reference the layer migration and its lint rules are built from. The code keeps its old folder names until each package moves; the checklist at the end lists what changes. Until a package has moved, [`hexagonal-architecture-by-package-type.md`](hexagonal-architecture-by-package-type.md) and `clis/pipeline/data/package-types.json` describe what is checked today. The retired "Clean architecture standard" under the archive is a different, older scheme. The first roles that exist as code are message, handler and the binding that runs them ([`libraries/use-case`](../../../libraries/use-case/SPEC.md), issue 121 section 5): every run of a use case is a span. `reporting-service` is the first package converted to them.

## 1. The six layers

Every package type uses the same six folders. A package has only the ones it needs.

```text
<package>/src/
├─ domain/                  the rules; no I/O
│  └─ <capability>/
├─ application/             the use cases
│  ├─ <capability>/
│  └─ ports/                what the use cases need from outside, in our words
├─ api/                     driving adapters: the outside calls us
│  └─ <capability>/
├─ infrastructure/          driven adapters: we call the outside; all I/O
│  └─ <capability>/
├─ di/                      composition root: reads configuration, builds adapters, binds each controller
└─ testing/                 doubles, contract tests, builders
```

A capability (jobs, editor, run) is a sub-folder inside each layer it touches: `domain/jobs/`, `api/jobs/`. It is never a top folder with layers of its own. `application/ports/` is the one fixed sub-folder.

What each layer means, in plain words:

- **domain** is what is true about the subject, written as types and pure functions. The same input always gives the same output. It does not know that a disk, a network, a clock or a screen exists.
- **application** is what the program does when asked: one use case per request. It decides the order of the steps, asks the domain for the rules, and asks a port for anything from outside. It does no I/O itself.
- **application/ports** is the list of things the use cases need from outside, named in our words (`CostStore`, not `Sqlite`). It holds interfaces, no code that runs.
- **api** is the doors in. Each door takes one kind of input (a CLI verb, an HTTP request, a URL, a tap on a screen), turns it into a request for one use case, and formats the answer for that door. It makes no decision.
- **infrastructure** is the doors out. Each adapter does one port's job with one technology (SQLite, Nx, GitHub, the file system, Pyodide). All I/O is here.
- **di** is the switchboard. It is the one place that reads configuration, builds the real adapters, and connects each door in to its use case and its answer format.
- **testing** is the stand-ins: an in-memory version of each port (a double), the test every adapter of a port must pass (a contract test), and test data builders.

## 2. Driving and driven, with one example: `wf ci plan`

A program sits between two sides.

- The **driving** side starts the work: CI or a person runs `wf ci plan`, a phone sends an HTTP request, a user taps a button. Code that receives it is a **driving adapter** and lives in `api/`. The outside calls it.
- The **driven** side is what the program needs to finish the work: Nx's task graph, the CI database, GitHub, the clock. Code that talks to it is a **driven adapter** and lives in `infrastructure/`. We call it, through a port.

The shard planning of `wf ci plan` (which test tasks go into which CI shard) is today one module family in `clis/pipeline` (`clis/pipeline/src/infrastructure/ci_plan.rs` and its neighbours), all of it in `infrastructure/`. After the migration it reads like this:

```text
 driving side              the program                                           driven side
 CI ──argv──▶ api ──PlanShards──▶ application ──TaskGraph, CostStore──▶ infrastructure ──▶ nx, CI database
              CiPlanVerb          PlanShardsHandler      (ports)          NxTaskGraph
              JsonLinePresenter ◀──ShardPlan──┘  │                        SqliteCostStore
                                                 ▼
                                         domain: Task, Job, Shard, pack(), JobError
 di: builds NxTaskGraph and SqliteCostStore, binds CiPlanVerb → PlanShardsHandler → JsonLinePresenter, once
```

| Step | Layer | Code | Role |
| --- | --- | --- | --- |
| 1. CI runs the verb | entry file | `wf`'s `main.rs` calls its `di::run()`, whose module imports every crate's `module()` | entry file (not a layer) |
| 2. the verb's route is found | di | the `pipeline` crate's `module()` holds `bind(CiPlanVerb, PlanShardsHandler, JsonLinePresenter)` | module |
| 3. argv becomes a message | api | `CiPlanVerb::parse` returns `PlanShards { stage }` | controller |
| 4. the use case runs | application | `PlanShardsHandler::handle` asks `TaskGraph` for the test tasks and `CostStore` for their measured seconds | handler |
| 5. what it needs from outside | application/ports | `TaskGraph`, `CostStore`, `Clock` | driven ports |
| 6. how that is fetched | infrastructure | `NxTaskGraph` runs `nx graph`; `SqliteCostStore` reads the CI database (the `ci-store` package) | adapters |
| 7. the rule | domain | `pack(tasks)` puts tasks into jobs of about equal seconds; `JobError::NoCost` when a task was never measured | domain service, value objects, domain error |
| 8. the answer | application | `ShardPlan` | read model |
| 9. the answer leaves | api | `JsonLinePresenter` prints one JSON line and returns exit code 0, or 2 on an error | presenter |
| tests | testing | `MemoryTaskGraph`, `MemoryCostStore`; `CostStoreContract` passes on `SqliteCostStore` over a temp file and on `MemoryCostStore`; `TaskBuilder` | doubles, contract, builder |

The application owns both kinds of port. The **driving (primary) port** is a message and its handler: what the program offers. The **driven (secondary) port** is the interface the handler needs. A controller is a driving adapter, not a port.

What this buys: a unit test runs `PlanShardsHandler` over `MemoryCostStore` in milliseconds; a switch from Nx to another task runner changes only `NxTaskGraph`; an HTTP route that serves the same plan adds one controller and one presenter in `api/` and nothing else.

The same shape in the app, when a user taps Run in the leetcode feature: the screen (`api/run/`) turns the tap into a `RunSolution` command; the `useRunSolution()` hook runs `runSolutionHandler` (`application/run/`) through the use cases `di/` bound to the ports; the handler asks the `CodeRunner` port; the Pyodide adapter (`infrastructure/pyodide/`) runs the code; the answer comes back as a read model that `RunResult` (`api/console/`) shows. (`RunResult` and the port, as `CodeRunnerPort`, exist today; the other names show the target.)

## 3. Allowed dependencies

Every dependency points inward. `api` → `application` → `domain`; `infrastructure` → `application/ports`, `domain`; `di` → everything; `testing` → everything but `di`.

| Layer | May import | Never imports | I/O | Test kind |
| --- | --- | --- | --- | --- |
| domain | domain; pure libraries (std, serde derives, zod) | application, api, infrastructure, di, testing; React, React Native, Expo, node built-ins | none: no file, network, process, environment, clock or randomness. Logging (`Logger.*`, `tracing`) is the one allowed effect | unit |
| application | domain, application (its own ports included) | api, infrastructure, di, testing | none; the clock and new ids come from the `Clock` and `IdGenerator` ports | unit, over doubles |
| api | application, domain | infrastructure, di, testing | only its own transport: reading argv and writing stdout, an axum request and response, rendering a view | flow |
| infrastructure | application/ports, domain | api, di, testing, the rest of application | all of it | contract |
| di | everything | nothing is off limits | reads configuration once | flow (one wiring smoke) |
| testing | everything but di | di | only what a stand-in needs (a temp dir, a loopback server) | none of its own; a double passes the same contract test as the adapter |

The "never imports" column is for production files. A test file in any layer may also import `testing/`.

- **Entry files are not a layer.** `main.rs`, the expo-router files under the app's `app/` folder, a tool's `index.ts`, Python's `__main__.py`: each one calls or mounts `di/` and does nothing else.
- **Between packages**: a package imports another package's `domain` and `application` (ports included) and, in tests, its `testing`. It never imports another package's `api`, `infrastructure` or `di`. A driver package (only `infrastructure`) is imported by the `infrastructure` and `di` of the package that wraps it. A feature imports no other feature; nothing under the features folder imports the app.
- **React in TypeScript packages**: allowed in `application` (hooks, stores, the ports context), `api` (components), `di` (providers) and `infrastructure` (a native view an adapter must render, such as a WebView host). Never in `domain`. TanStack Query is named in `application` (query hooks) and `di` (the client) only.
- **No DI framework.** Rust ports are traits and the module is plain code; TypeScript ports are types and adapters are factory functions, not classes. No reflection, no lookup by type at run time.

## 4. Roles, layer by layer

A role is a stereotype: one trait in Rust, one exported type in TypeScript, one `Protocol` or base shape in Python. Each role is allowed in exactly one layer, and every public type plays one role. A type that plays none is a finding: it is either a missing role or a misplaced helper.

The vocabulary is the overlap of five known ones, so a reader of any of them can read this code: Cockburn's ports and adapters (driving and driven, 2005 and 2015), Martin's Clean Architecture (entities, use cases, controllers, presenters), Evans' Domain-Driven Design (value object, entity, aggregate, event, repository, factory, specification), jMolecules (the same roles as Java types, checked by ArchUnit) and the stereotypes of Spring and NestJS (controller, guard, interceptor, module).

Naming, everywhere: Rust and TypeScript types are `PascalCase`; TypeScript values and functions `camelCase`; Python functions `snake_case` and classes `PascalCase`. The **Name** column gives the rule and one example.

Python is the fuzzer under `clis/fuzzer` today (`wf fuzzer check-code` checks it). Its ports are already `typing.Protocol` classes (`clis/fuzzer/application/ports.py`).

### domain

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| value object | equal by value, immutable, valid by construction | struct deriving `Clone, Eq`, `impl ValueObject`, built with `TryFrom` | `ValueObject<T, 'Name'>` (a branded type) built only by `parseX(raw): Result<X, XError>`, or a Zod schema with `.brand()` | `@dataclass(frozen=True)` that checks itself in `__post_init__` | a noun of what it is: `Seconds`, `StageName` |
| identifier | the typed id of one aggregate; ids of two aggregates cannot be mixed | `struct TaskId(String)`, `impl Identifier` | `Identifier<'Task'>` | `TaskId = NewType("TaskId", str)` | aggregate + `Id`: `TaskId` |
| entity | equal by identity; belongs to one aggregate | `impl Entity { type Aggregate; type Id; fn id() }` | `Entity<TaskId>` | frozen dataclass with an `id` field | a noun: `Task` |
| aggregate root | the consistency boundary; the only thing a repository loads and saves; refers to another aggregate by id only | `impl AggregateRoot` (an `Entity` whose aggregate is itself); `Association<A>` for a reference | `AggregateRoot<LaneId>`, changed by pure functions that return a new one; `Association<A>` | frozen dataclass changed with `dataclasses.replace` | a noun: `Job` |
| domain event | a fact that happened; immutable | `impl DomainEvent` | `DomainEvent<'ShardsPlanned'>` (a `kind` literal) | frozen dataclass | noun + past participle: `ShardsPlanned` |
| domain error | a broken invariant of one aggregate or value object, never an I/O failure | one enum per aggregate, `impl DomainError` | `DomainError<'NoCost'>`, a union returned in a `Result` | an exception class raised by the domain | aggregate + `Error`; a variant names the rule: `JobError::NoCost` |
| factory | builds a valid aggregate when one parse is not enough | `impl Factory { Input, Output, Error, create }` | `Factory<Input, Job, JobError>`: `createJob(input)` | `Job.create(...)` classmethod | `LaneFactory` (Rust), `createJob`, `create_lane` |
| specification | a business rule over one subject; composes with and, or, not | `impl Specification<T>` | `Specification<T>`, combined with `and(a, b)` | `Callable[[T], bool]` | an adjective: `Measured` (Rust), `isMeasured`, `is_measured` |
| domain service | a pure function over several values that belongs to none of them | free `pub fn` (no trait) | exported pure function | module-level function | a verb: `pack` |

### application

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| command | a request to change state; it names its answer | struct, `impl Message { type Output }` and `impl Command` | `Command<Output> & { kind: 'RecordCosts' }` | frozen dataclass | imperative verb + noun: `RecordCosts` |
| query | a question that changes nothing; it names its answer | struct, `impl Message` and `impl Query` (its output is a read model) | `Query<ShardPlan> & { kind: 'PlanShards' }` | frozen dataclass | asking verb + noun: `PlanShards`, `CountShards` |
| read model | what a query answers: a flat view, not a domain object | `impl ReadModel` | `ReadModel`: a `readonly` type of primitives | frozen dataclass | a noun of the answer: `ShardPlan` |
| handler (use case) | the one use case of one message; the primary port; it can return only the message's answer | `impl Handler<M> for PlanShardsHandler` from the `use-case` crate; it owns its ports (an `Arc<dyn Port>` or a generic parameter, never a borrowed field) and is run only through the `UseCase` that `di/` binds it into, which traces it | `planShardsHandler: Handler<PlanShards, Ports>` from `@lib/use-case`, a function of the message and its ports; `di/` binds it with `bindUseCases`, and in the app a hook `usePlanShards()` runs it | a class with the ports in `__init__` and `__call__(message) -> Output` | message + `Handler`: `PlanShardsHandler`; hook `use` + message |
| event handler (policy) | reacts to a domain event; the other way a use case starts | `impl EventHandler<E>` | `EventHandler<E>` | a callable class | event + `Policy`: `ShardsPlannedPolicy` |
| store (TypeScript app only) | client state one or more screens share | none | a zustand store; when it persists, through a storage port that `di/` passes in | none | `use` + noun + `Store`: `useEditorSettingsStore` |
| repository (driven port) | loads and saves one aggregate, in domain words | `trait JobRepository: Repository<Job>` | `type JobRepository = Repository<Job>` | `Protocol` | aggregate + `Repository` |
| gateway (driven port) | a request to a system we do not own | a trait in `application/ports/` (`Gateway { Request, Response }` when it is one call) | `Gateway<Request, Response>` or a named port type | `Protocol` | what it provides, no technology: `TaskGraph`, `LeetCodeGateway` |
| publisher, clock, id generator (driven ports) | hand events on; give the time and new ids so the core never reads them | `EventPublisher<E>`, `Clock`, `IdGenerator<I>` | `EventPublisher<E>`, `Clock`, `IdGenerator<I>` | `Protocol` | `Clock`, `IdGenerator`, noun + `Publisher` |
| other driven port | anything else the use cases need from outside | a trait in `application/ports/` | a type in `application/ports/` | `Protocol` in `application/ports/` | what it provides, no `Port` suffix: `CostStore`, `CodeRunner` (today `CodeRunnerPort`) |
| ports object (TypeScript app only) | every port of one feature, built once by `di/` and handed to `bindUseCases`; a hook never sees it | none | `type LeetCodePorts` | none | feature + `Ports` |
| use cases and their context (TypeScript app only) | what `bindUseCases` returned, read by hooks | none (a route holds its `UseCase`) | `type LeetCodeUseCases = UseCases<typeof handlers>`, its React context and `useLeetCode()`, which throws outside the provider | none | feature + `UseCases` |

A trait or type in `application/ports/` is a driven port by where it is; it needs no marker.

### api (driving adapters)

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| controller | turns one kind of outside input (argv, an HTTP request, a WebSocket call, a URL, a screen event) into one message; no decision (a NestJS pipe is its `parse`) | `impl Controller { type Message; const ROUTE; fn parse }` | `Controller<M>`; in the app a route module (URL to screen) or a screen component (events to messages) | a function per argparse sub-command that returns a message | route + `Verb` (CLI), `Route` (HTTP or URL), `Screen` (a view): `CiPlanVerb`, `HealthRoute`, `RunScreen` |
| presenter | formats one answer for the transport | `impl Presenter<O>` (prints, returns the exit code) or the axum response mapper | `Presenter<O, View>`: an exit code after a JSON line, an HTTP response, the props of a view | `present_x(answer) -> int` | format + `Presenter`: `JsonLinePresenter` |
| view component (TypeScript app only) | renders props; calls one hook at most | none | React component | none | a noun: `RunResult` |
| guard | a precondition on the input before any handler runs (authorization, an allow-list) | `impl Guard` | `Guard`; in the app a redirect in a route module | a function | condition + `Guard`: `AllowListGuard` |
| interceptor | wraps a handler with a cross-cutting concern (timing, a log line) without changing its contract | `impl Interceptor { around }` | `Interceptor`, a higher-order function | a decorator | concern + `Interceptor`: `TimingInterceptor`; TypeScript `withTiming` |

### infrastructure (driven adapters)

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| adapter | implements one driven port over one technology | struct with `impl CostStore for SqliteCostStore` and `impl Adapter { Port, TECHNOLOGY, as_port }` (`as_port` compiles only when the port is implemented) | factory `createSqliteCostStore(config): Adapter<CostStore>` (the return type makes the compiler check the port) | a class that satisfies the port's `Protocol` | technology + port: `SqliteCostStore`, `NxTaskGraph`; factory `create` + that |
| mapper | converts between a technology's model (a row, a JSON payload) and a domain type | `impl Mapper { Wire, Domain, to_domain, to_wire }` | `Mapper<Wire, Domain>`; the Zod schema of a wire payload sits beside it | `to_domain()`, `to_wire()` functions | wire model + `Mapper`: `CostRowMapper` |
| driver | a client of one technology with that technology's own API; no port of ours; adapters wrap it | `impl Driver { TECHNOLOGY }`, usually its own `rust-lib` (cdp, cli-http, telemetry) | `Driver`; a module over one library | a module over one library | the technology: `Cdp`, `CliHttp` |
| table and migration (db-package only) | the database's schema and its history | SeaORM `DeriveEntityModel`, `MigrationTrait`, `.sql` files | a Drizzle table, if one is ever added | none | table name; `m0004_dispositions` |

### di (composition root)

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| config | read once, from the environment, at the start | `impl Config { fn load(env) }` | `ConfigLoader<C>`; in the app the literal `process.env.EXPO_PUBLIC_X` reads (Expo inlines only literal reads), and nowhere else | frozen dataclass plus `load(environ)` | package + `Config`: `PipelineConfig`; `loadLeetCodeConfig` |
| module | the one place that names concrete types: builds the adapters, binds each controller to the handler of its message and a presenter, adds guards and interceptors, imports other modules | `Module::bind(controller, handler, presenter)` (the compiler checks the message and its answer line up), `guard`, `intercept`, `import`; `pub fn module(config) -> Module` and `pub fn run()`; a service's `app(config) -> Router` | `createModule()`; in the app the feature container (builds the ports object, merges overrides, provides the context) and the feature layout that mounts it | `module(config)`, `run(argv) -> int` | `module()`, `run()`; feature + `Container`, feature + `Layout` |

Each crate exposes one `module()`; `wf`'s root imports them all, so a verb that is not bound does not exist.

### testing

| Role | What it is | Rust | TypeScript | Python | Name |
| --- | --- | --- | --- | --- | --- |
| double | an in-memory adapter of one port | `impl Double` (an `Adapter` with `TECHNOLOGY = "memory"`), behind the `testing` feature | `Double<Port>`: `createMemoryCostStore()` | class | `Memory` + port: `MemoryCostStore` |
| contract test | the behaviour every adapter of a port must show; run against the real adapter and the double | `impl Contract { type Port; fn verify }`, run by `verify::<CostStoreContract, _>(&adapter)` | `Contract<Port>`, run by `verify(contract, adapter)` | `verify_cost_store(store)` run on both | port + `Contract`: `CostStoreContract` |
| builder | test data with valid defaults; the test sets only what matters | `impl Builder` (`Default` plus `build`) | `Builder<T>`: `aTask({ seconds: 5 })` | `a_task(**overrides)` | `TaskBuilder` (Rust), `a`/`an` + noun |
| fixture, golden file, fake server | data and fake processes the tests read | files under `testing/` | files under `testing/` (a feature's e2e fake servers too) | files under `testing/` or `tests/` | — |

### Other languages and formats

| Language or format | In the repo today | Layer | Role |
| --- | --- | --- | --- |
| SQL | migrations of `fuzzer-store` under its `infrastructure/migrations/` | infrastructure of the db-package that owns the database | migration |
| Zod | the db-ts schemas (generated), schemas of domain values in features and contracts packages, schemas of wire payloads | domain for a record or a value object's parser; infrastructure for a wire payload | value object parser; mapper |
| Drizzle | none | would be infrastructure of the db-package that owns the database, exclusive to it like a SeaORM entity | table |
| ts-rs bindings | `bindings/*.ts` of each db-package, generated from the Rust records | input to the db-ts `domain/` schemas | generated record types |
| Swift | an XCUITest input runner and a network proxy under the wf-harness `infrastructure/ios/`, a QR helper of the rca pairing site | infrastructure | driver: a program a Rust adapter runs |
| Kotlin, Java | none; Android is reached through adb from Rust | an Expo native module would be a driver in infrastructure, its TypeScript binding an adapter | driver |
| Lua | e2e cases at the repo root's `e2e/` folder, conductor-serve fixtures | testing; they are test cases, not packages | e2e case, fixture |
| Shell | hooks, Docker entrypoints, deploy and CI-action scripts, the shell twin of `libraries/waits` | none: an entry file or glue; a decision in it moves into wf | entry file; a per-language implementation of a spec |
| HTML templates | pages of the rca pairing site | api | the view of a presenter |
| Terraform, YAML, JSON, Dockerfiles | infra, CI, lint configs | none (`config` package type) | none |

### Role signatures

The Rust traits (`.agents/tmp/layers-sketch.rs`, which compiles with rustc 1.88 and 1.97 and passes one Given/When/Then test):

```rust
// domain/: what the business knows; no I/O, no clock, no randomness, no ports
pub trait ValueObject: Clone + Eq + Debug {}
pub trait Identifier: ValueObject + Hash + Ord {}
pub trait Entity { type Aggregate: AggregateRoot; type Id: Identifier; fn id(&self) -> &Self::Id; }
pub trait AggregateRoot: Entity<Aggregate = Self> + Sized {}
pub struct Association<A: AggregateRoot>(pub A::Id);
pub trait DomainEvent: Clone + Debug {}
pub trait DomainError: Debug {}
pub trait Factory { type Input; type Output: AggregateRoot; type Error: DomainError;
    fn create(&self, input: Self::Input) -> Result<Self::Output, Self::Error>; }
pub trait Specification<T> { fn is_satisfied_by(&self, subject: &T) -> bool; /* and, or, not */ }
// application/: use cases (primary ports) and, in application/ports/, the driven ports they own
pub trait Message { type Output; type Error; }   // in the `use-case` crate, with the async `Handler`
pub trait Command: Message {}
pub trait ReadModel: Clone + Debug {}
pub trait Query: Message<Output: ReadModel> {}
pub trait Handler<M: Message> { fn handle(&self, message: M) -> impl Future<Output = Result<M::Output, M::Error>> + Send; }
pub trait EventHandler<E: DomainEvent> { fn on(&self, event: &E) -> Result<(), AppError>; }
pub trait Repository<A: AggregateRoot> { fn find(&self, id: &A::Id) -> Result<Option<A>, PortError>; fn save(&self, a: &A) -> Result<(), PortError>; }
pub trait Gateway { type Request; type Response; fn send(&self, r: Self::Request) -> Result<Self::Response, PortError>; }
pub trait EventPublisher<E: DomainEvent> { fn publish(&self, event: E) -> Result<(), PortError>; }
pub trait Clock { fn now(&self) -> SystemTime; }
pub trait IdGenerator<I> { fn next_id(&self) -> I; }
// api/: driving adapters
pub trait Controller { type Message: Message; const ROUTE: &'static str;
    fn parse(&self, input: &[String]) -> Result<Self::Message, AppError>; }
pub trait Presenter<O> { fn present(&self, answer: Result<O, AppError>) -> i32; }
pub trait Guard { fn allow(&self, route: &str, input: &[String]) -> Result<(), AppError>; }
pub trait Interceptor { fn around(&self, route: &str, run: &mut dyn FnMut() -> i32) -> i32; }
// infrastructure/: driven adapters; all I/O
pub trait Adapter { type Port: ?Sized; const TECHNOLOGY: &'static str; fn as_port(&self) -> &Self::Port; }
pub trait Mapper { type Wire; type Domain;
    fn to_domain(wire: Self::Wire) -> Result<Self::Domain, PortError>; fn to_wire(d: &Self::Domain) -> Self::Wire; }
pub trait Driver { const TECHNOLOGY: &'static str; }
// di/: composition root
pub trait Config: Sized { fn load(env: &dyn Fn(&str) -> Option<String>) -> Result<Self, AppError>; }
impl Module {
    pub fn bind<C, H, P>(self, controller: C, handler: H, presenter: P) -> Self
    where C: Controller, H: Handler<C::Message>, P: Presenter<<C::Message as Message>::Output>;
    pub fn guard(self, g: impl Guard) -> Self;
    pub fn intercept(self, i: impl Interceptor) -> Self;
    pub fn import(self, other: Module) -> Self;
    pub fn dispatch(&self, route: &str, input: &[String]) -> Option<i32>;
}
// testing/: behind the `testing` feature
pub trait Double: Adapter {}
pub trait Contract { type Port: ?Sized; fn verify(port: &Self::Port); }
pub fn verify<C: Contract, A: Adapter<Port = C::Port>>(adapter: &A);
pub trait Builder: Default { type Output; fn build(self) -> Self::Output; }
```

The sketch's ports are synchronous for brevity. A real port that does I/O is `async` (`async fn` in the trait, or `async_trait` where it must be object safe), as `FuzzerStore` in `fuzzer-store` is today.

The TypeScript twin (`.agents/tmp/layers-sketch.ts`: `tsc --noEmit --strict` passes on TypeScript 7.0.2, the repo's compiler, and 6.0.2; its Given/When/Then test runs under Node's type stripping):

```ts
export type Result<T, E> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: E };
// domain/
export type ValueObject<T, Name extends string> = T & { readonly [brand]: Name };
export type Identifier<Name extends string> = ValueObject<string, `${Name}Id`>;
export type Entity<Id extends Identifier<string>> = { readonly id: Id };
export type AggregateRoot<Id extends Identifier<string>> = Entity<Id> & { readonly [root]: true };
export type Association<A extends AggregateRoot<Identifier<string>>> = { readonly ref: A['id'] };
export type DomainEvent<Kind extends string> = { readonly kind: Kind };
export type DomainError<Kind extends string> = { readonly kind: Kind; readonly message: string };
export type Factory<Input, Output extends AggregateRoot<Identifier<string>>, Err extends DomainError<string>> = (input: Input) => Result<Output, Err>;
export type Specification<T> = (subject: T) => boolean;
// application/ and application/ports/
export type Message<Output> = { readonly kind: string; readonly [answer]?: Output };
export type OutputOf<M> = M extends Message<infer Output> ? Output : never;
export type Command<Output = void> = Message<Output> & { readonly [intent]?: 'command' };
export type ReadModel = { readonly [field: string]: Primitive | readonly Primitive[] };
export type Query<Output extends ReadModel> = Message<Output> & { readonly [intent]?: 'query' };
export type Handler<M extends Message, Ports> = (message: M, ports: Ports) => AnswerOf<M>;   // in `@lib/use-case`; the answer names its promise, an error is thrown
export type EventHandler<E extends DomainEvent<string>> = (event: E) => Promise<Result<void, AppError>>;
export type Repository<A extends AggregateRoot<Identifier<string>>> = { find(id: A['id']): Promise<Result<A | undefined, PortError>>; save(aggregate: A): Promise<Result<void, PortError>> };
export type Gateway<Request, Response> = { send(request: Request): Promise<Result<Response, PortError>> };
export type EventPublisher<E extends DomainEvent<string>> = { publish(event: E): Promise<Result<void, PortError>> };
export type Clock = { now(): Date };
export type IdGenerator<I extends Identifier<string>> = { nextId(): I };
// api/
export type Controller<M extends Message<unknown>> = { readonly route: string; parse(input: readonly string[]): Result<M, AppError> };
export type Presenter<O, View = number> = (answer: Result<O, AppError>) => View;
export type Guard = (route: string, input: readonly string[]) => Result<void, AppError>;
export type Interceptor = (route: string, run: () => Promise<number>) => Promise<number>;
// infrastructure/
export type Adapter<Port> = Port & { readonly technology: string };
export type Mapper<Wire, Domain> = { toDomain(wire: Wire): Result<Domain, PortError>; toWire(domain: Domain): Wire };
export type Driver = { readonly technology: string };
// di/
export type ConfigLoader<C> = (env: (name: string) => string | undefined) => Result<C, AppError>;
export type Module = {
  bind<M extends Message<unknown>>(controller: Controller<M>, handler: Handler<M>, presenter: Presenter<OutputOf<M>>): Module;
  guard(guard: Guard): Module; intercept(interceptor: Interceptor): Module; import(other: Module): Module;
  dispatch(route: string, input: readonly string[]): Promise<number | undefined>;
};
// testing/
export type Double<Port> = Adapter<Port> & { readonly technology: 'memory' };
export type Contract<Port> = { verify(port: Port): Promise<void> };
export type Builder<T> = (overrides?: Partial<T>) => T;
```

Both sketches are scratch files (`.agents/tmp/` is not committed). They become one small `rust-lib` crate of our own (about 120 lines, no procedural macros) and one `ts-lib`; not `hexser` and not a port of jMolecules, because the roles are traits and types the compilers already check, and a dependency would add macros for names we can write. Until then the two listings above are the reference.

## 5. Package types and where each file goes

Each type is defined by what the package **is**; the third column decides membership.

| Type | It is | It is this type when | Layers it has | Never holds |
| --- | --- | --- | --- | --- |
| `rust-service` | a deployed, long-running Rust process that serves a network API | it listens on a port and is deployed | a crate pair: the core crate has `domain`, `application`, `testing`; the service crate has `api`, `infrastructure`, `di`, `testing` | a handler in `api`; I/O in the core crate |
| `rust-cli` | a short-lived Rust process that a person, CI or an agent runs through `wf`: arguments in, one JSON object and an exit code out | it is a `wf` verb family | all six; one controller per verb; the crate's command table becomes the bindings of `di::module()` | logic in a controller; a verb not bound in `di` |
| `rust-lib` | a crate no process runs alone, used by other crates | it has no `main.rs` and no deploy | one kind per layer set: **kernel** (`domain`: value objects and messages shared across a seam, e.g. the `agent-api-*` and `exec-*` crates), **capability** (`application`: handlers and ports, e.g. the `rca-group-*` crates), **driver** (`infrastructure`: a technology client, e.g. cdp, cli-http, telemetry), **testkit** (`testing`); the role crate has all six, each defining its layer's roles | an adapter of a port it does not own: a driver exposes the technology's API and the consumer's adapter wraps it |
| `db-package` | the one owner of one database: its schema, migrations and record types, in Rust and TypeScript | it holds the migrations of a database | `domain` (records), `application` (read models, report assembly, rules; ports in `application/ports/`), `infrastructure` (SeaORM entities, migrations, repositories, mappers), `testing`; its `ts/` side is a `db-ts` | a second package that migrates the same database |
| `db-ts` | the TypeScript mirror of a `db-package`'s records | it is the `ts/` side of a `db-package` | `domain` (Zod schemas generated from the ts-rs bindings, their inferred types, hand-written envelopes), `testing` | a function with a decision |
| `ts-feature` | one user-facing capability of the app, a slice from screen to data | it owns a screen or flow and a route | all six; a **presentation feature** has `api`, `testing`, and `application` once it has local state | an import of another feature; `infrastructure` from `api` |
| `ts-lib` | shared TypeScript used by features or the app | features import it, it imports no feature | one kind per layer set: **kernel** (`domain`: types, contracts, pure functions), **component library** (`domain` for theme tokens, `api` for components), **port library** (`domain`, `application` with `ports/`, `infrastructure`: logging, the skins), **driver** (`infrastructure`), **harness** (`infrastructure` and `di`: the flow-test harness), **composition kit** (`di`: `@lib/app-di`) | app state; a route |
| `ts-tool` | a standalone TypeScript program with its own entry point (dev tooling, a harness runner, the hook runtime) | it is run directly, not imported by the app | all six; the entry file calls `di` | logic in the entry file |
| `ts-app` | the composition shell: routes and platform shims, no feature logic | it is `frontend/mla-tamagui` | `di` (the root module), `infrastructure` (platform shims), and expo-router's `app/` folder of one-line route files | a component; a hook with a decision |
| `config` | declarative files with no decision | nothing in it branches | none | code |
| Python package (no manifest type yet) | a Python program under `clis/` | it has an `__init__.py` package root | all six; `__main__.py` calls `di` | I/O outside `infrastructure` |

### Where a file goes

| A … | Goes in | Role | Example |
| --- | --- | --- | --- |
| value, rule or pure function | `domain/<capability>/` | value object, specification, domain service | `Seconds`, `isMeasured`, `pack` |
| feature flag default | `domain/featureFlags.ts`; `di/` resolves it once; `api/` reads it through a hook in `application/` | value object, config | `aiEdit` |
| Zod schema of a domain value or a database record | `domain/` (in a `db-ts`, generated) | value object parser | the schema of a crawl run |
| Zod schema of a wire payload (an HTTP or WebSocket body) | `infrastructure/<capability>/`, beside its adapter | mapper | the schema of a thread event on the wire |
| command, query, read model | `application/<capability>/` | message, read model | `PlanShards`, `ShardPlan` |
| use case | `application/<capability>/` | handler | `PlanShardsHandler`, `runSolutionHandler` |
| React hook that runs a use case or reads ports | `application/<capability>/` | handler (the app's form of it) | `useRunSolution` |
| zustand store | `application/<capability>/`; persisted through a storage port from `di/` | store | `useEditorSettingsStore` |
| port, the feature's ports object, its React context and `use<Feature>Ports()` | `application/ports/` | driven port | `CodeRunner`, `LeetCodePorts`, `useLeetCodePorts` |
| screen or component | `api/<capability>/` | controller (a screen), view | `RunScreen`, `RunResult` |
| route module that the app re-exports (one per URL) | `api/<capability>/`, named `<Name>Route.tsx`; a package feature exports them as `"./routes/*": "./src/api/*Route.tsx"` | controller (URL to screen); a redirect in it is a guard | `ThreadRoute` |
| CLI verb, its help text | `api/<capability>/` | controller, presenter | `CiPlanVerb`, `JsonLinePresenter` |
| HTTP or WebSocket route (an axum handler) | `api/<capability>/` of the service crate | controller, presenter | `HealthRoute` |
| check of a request token | `api/` | guard | `TokenGuard` |
| router assembly (`app(config) -> Router`, shared by `main` and the flow tests) | `di/` | module | `di::app` |
| code that calls a technology for a port | `infrastructure/<capability>/` | adapter | `SqliteCostStore`, `createPyodideCodeRunner` |
| client of one technology (cdp, http, adb) | `infrastructure/`, its own driver crate when shared | driver | `Cdp` |
| SeaORM entity, migration (`.rs` or `.sql`), Drizzle table | `infrastructure/` of the db-package only | table, migration | `m0004_dispositions` |
| reading an environment variable or `process.env.EXPO_PUBLIC_*` | `di/` only | config | `PipelineConfig` |
| context provider, the feature's container, the layout that mounts it | `di/` | module | `LeetCodeContainer`, `LeetCodeLayout` |
| double, contract test, builder, fake server, fixture | `testing/` | double, contract, builder | `MemoryCostStore`, `CostStoreContract`, `aTask` |
| unit test | beside the code it tests, in its layer (`__tests__/`, `#[cfg(test)]`) | none | `domain/jobs/__tests__/pack.test.ts` |
| flow test | `api/__tests__/` (TypeScript); the crate's `tests/flow/` (Rust) | none | one flow per route |
| contract test run | `infrastructure/__tests__/`; the crate's `tests/contract/` | none | `CostStoreContract` over both adapters |
| e2e case (Lua) | the repo root's `e2e/` folder; not part of a package | test case | `editor-typing.lua` |

### Target trees

Placeholders: `<name>` is the package, `<capability>` a capability folder. Examples in each line are the target names of today's code or illustrative.

`rust-service` (a crate pair):

```text
backend/<service>/
├─ core/src/                       the core crate: no I/O crate in its Cargo.toml
│  ├─ domain/<capability>/         value objects, aggregates, events, errors, specifications, domain services
│  ├─ application/<capability>/    commands, queries, read models, handlers, policies
│  ├─ application/ports/           Repository, Gateway, Clock, IdGenerator and the service's own ports
│  ├─ testing/                     doubles, contract tests, builders (feature `testing`)
│  └─ lib.rs
└─ service/src/                    the service crate
   ├─ api/<capability>/            axum routes as controllers (HealthRoute), response presenters, guards (TokenGuard), interceptors
   ├─ infrastructure/<capability>/ adapters (reqwest, sqlx, process), mappers
   ├─ di/                          Config::load, module(), app(config) -> Router for main and the flow tests
   ├─ testing/                     loopback servers and fixtures for the contract tests
   └─ main.rs                      di::run()
```

`rust-cli` (the running example):

```text
clis/<crate>/src/
├─ domain/<capability>/            Task, Job, Shard, pack(), JobError
├─ application/<capability>/       PlanShards, ShardPlan, PlanShardsHandler
├─ application/ports/              TaskGraph, CostStore, Clock
├─ api/<capability>/               CiPlanVerb (ROUTE "ci plan"), JsonLinePresenter, the verb's help text
├─ infrastructure/<capability>/    NxTaskGraph, SqliteCostStore, CostRowMapper
├─ di/                             PipelineConfig, module() (the old command table), run()
├─ testing/                        MemoryTaskGraph, MemoryCostStore, CostStoreContract, TaskBuilder (feature `testing`)
├─ lib.rs                          declares the six modules; wf's root calls di::module()
└─ main.rs                         the crate's thin test binary: di::run()
```

`rust-lib` (one of the kinds, never all at once, except the role crate):

```text
<crate>/src/
├─ domain/          kernel: value objects and messages shared across a seam
├─ application/     capability: handlers
│  └─ ports/        and the ports they own
├─ infrastructure/  driver: one technology's client
├─ testing/         testkit: doubles shared by many crates
└─ lib.rs
```

`db-package` and its `db-ts`:

```text
dbs/<name>/
├─ src/domain/                     records of the tables (value objects), the ts-rs export
├─ src/application/                read models, report assembly, regression rules
│  └─ ports/                       repository ports, the open() constructor trait
├─ src/infrastructure/             SeaORM entities, migrations (.rs, .sql), repositories (adapters), mappers
├─ src/testing/                    in-memory doubles (feature `testing`)
├─ bindings/*.ts                   ts-rs output, committed
└─ ts/src/
   ├─ domain/                      one generated Zod schema per binding, a generated barrel, hand-written envelopes
   ├─ testing/                     fixtures that parse against the schemas
   └─ index.ts
```

`ts-feature`:

```text
frontend/mla-tamagui/features/<name>/
├─ domain/<capability>/            value objects, entities, Zod schemas of domain values, specifications, pure functions, bundled catalogues; featureFlags.ts
├─ application/<capability>/       messages, handlers (xHandler), hooks (useX), stores (useXStore)
├─ application/ports/              the port types, <Feature>Ports, its context and use<Feature>Ports()
├─ api/<capability>/               screens, components, presenters, and the route modules the app re-exports (<Name>Route.tsx, one per URL)
├─ infrastructure/<capability>/    adapters createXY(config), mappers, wire Zod schemas, native view hosts
├─ di/                             <Feature>Container (builds adapters, merges overrides, provides the ports), <Feature>Layout (mounts it), config reads
├─ testing/                        doubles, e2e fake servers, render helpers
└─ index.ts                        the barrel; with the *Route modules, <Feature>Layout and testing, the only public surface
```

A presentation feature has `api/`, `testing/` and, once it has local state, `application/`. It grows `domain/`, `application/ports/`, `infrastructure/` and `di/` with its first backend call, persisted store or business rule.

Other choice for the route modules: one fixed folder under `api/` that holds them all. It keeps the URL files together, but adds a second fixed sub-folder beside `application/ports/`.

Rules inside a feature:

- Place a file by what it does, asking in this order: it touches I/O, a library or a native API → `infrastructure/`; it is a port → `application/ports/`; a React hook or store → `application/`; a React view or a route module → `api/`; wiring → `di/`; anything else, which is pure → `domain/`.
- An adapter is a factory `create<Tech><Port>(config, io?)` with an injectable `fetch`, `WebSocket` or storage. Network globals appear nowhere else.
- A native view (a WebView, a Skia canvas) is `api/`; the page or engine behind it that a port names (the CodeMirror host) is `infrastructure/`. Device services (clipboard, Linking, expo-updates) are called where used; one becomes a port only when a test must drive or observe it.
- `use<Feature>Ports()` throws outside its provider. `di/` is the only reader of `@lib/app-di`: it builds the adapters from `@lib/app-config` values and merges overrides typed `Partial<<Feature>Ports>`.
- A route whose screen reads `use<Feature>Ports()` sits under the one `app/` subtree whose `_layout.tsx` re-exports that feature's layout; a shell flow test renders every feature route and fails on a missing provider.
- A fixture mode that ships in the product (leetcode's `EXPO_PUBLIC_LEETCODE_FIXTURES`) stays in `infrastructure/`, and `testing/` re-exports it.
- A capability stays inside the feature that uses it. It becomes a library only when a second feature needs it, or when it is a pure engine behind a port that needs no app code (`@lib/code-editor-api`). Features never import each other, so a separate "editor feature" that another feature imports is not an option.
- An adapter over a library's own wire (the rpc adapters of `@lib/code-editor-api`) lives in the library; an adapter over a technology the app chose (CodeMirror behind the editor's document port) lives in the `infrastructure/` of the feature that composes it.

`ts-lib` (one of the kinds):

```text
frontend/libraries/<name>/src/
├─ domain/          kernel or pure library: types, Zod schemas, pure functions; a component library's theme tokens
├─ application/     rules and hooks that take ports
│  └─ ports/        KeyValueStorage, Transport
├─ api/             component library: atoms/, molecules/, organisms/ (one door to tamagui, one to lucide)
├─ infrastructure/  adapters and drivers: the only files that import Expo modules or AsyncStorage, or touch fetch, window or process.env; platform forks (*.native.ts)
├─ di/              composition kit only (@lib/app-di)
├─ testing/         doubles, exported as ./testing
└─ index.ts
```

A library has no `di/` of its own otherwise: the host app composes it.

`ts-tool`:

```text
<tool>/src/
├─ domain/          the tool's rules (the hook runtime's deny decisions)
├─ application/     handlers; ports/ for what they need
├─ api/             entry verbs, hook events, pages
├─ infrastructure/  adapters: files, processes, the network
├─ di/              wiring
├─ testing/
└─ index.ts         the entry file: one call into di
```

`ts-app`:

```text
frontend/mla-tamagui/
├─ app/                            expo-router's route files (Expo needs this folder): each a one-line re-export of a feature's *Route module or <Feature>Layout; app/_layout.tsx mounts di/
├─ di/                             the root module: providers, the logger and crash handler install, library ports wired to adapters
├─ infrastructure/                 platform shims that implement library ports (device-lab, the WebView web shim)
├─ features/                       the ts-feature packages it composes, each its own package
└─ tests/                          one flow per route; the one root test folder
```

`config`: no folders; files only.

A Python package:

```text
clis/<name>/
├─ domain/          frozen dataclasses, pure functions
├─ application/     handlers; ports/ (typing.Protocol)
├─ api/             argparse verbs (controllers), presenters
├─ infrastructure/  adapters, drivers (the browser and device drivers)
├─ di/              config, module(), run(argv) -> int
├─ testing/         doubles, builders
├─ tests/           pytest files
└─ __main__.py      raise SystemExit(di.run(sys.argv[1:]))
```

## 6. Migration map

Old folder names appear in this map and in the checklist after it, which says what each old name becomes, and nowhere else in this doc. Crate folders (a service's `core` and `service` crates) keep their names; only the layer folders inside them change.

| Package type | Today | Target |
| --- | --- | --- |
| `rust-service` | core crate: `domain/`, `application/`, `application/ports.rs`, `testing.rs`; service crate: `api/`, `infrastructure/`, `main.rs`, root `compose.rs` or `ports.rs`, the router assembly in `api/` (remote-chat-agent's `api/app.rs`, leetcode-backend's `api/mod.rs`) | `ports.rs` → `application/ports/`; `testing.rs` → `testing/`; `compose.rs`, the router assembly and the settings → `di/`; `main.rs` → one line |
| `rust-cli` | `domain/`; `infrastructure/` holds the verbs, their parsing and printing, the I/O and most rules; port traits sit in `infrastructure/` (harness-core's `Device`, the secrets `Backend`); `testing/`; the `COMMANDS` table and help in `lib.rs`; the thin test binary in `src/bin/<name>.rs`; wf's root composition in `clis/wf` (`main.rs`, `infrastructure/routes.rs`) | rules → `domain/`; use cases → `application/`; traits → `application/ports/`; parsing and printing → `api/`; I/O stays in `infrastructure/`; `COMMANDS` → `di::module()`; the thin test binary → `src/main.rs` (Cargo names it after the crate); `routes.rs` → the `di/` of `clis/wf`, which imports every crate's `module()` |
| `rust-lib` | `domain/`, `application/`, `infrastructure/`, `testing/`; flat crates with no layer folder; a root `bin/` | the same four; a flat crate's files → `domain/` (kernel) or `infrastructure/` (driver); a binary moves to a `rust-cli` |
| `db-package` | `domain/`, `application/` with `ports.rs` and `ports_*.rs`, `infrastructure/`, `testing/` | the ports → `application/ports/`; the rest stays |
| `db-ts` | `schema/`, `testing/` | `schema/` → `domain/` |
| `ts-feature` | `domain/` (with `domain/ports.ts`), `data/`, `state/` (hooks, stores, `state/ports.tsx`), `ui/`, `di/`, `routes/` (route modules and `_layout.tsx`), `testing/`; leetcode's `plan/` sub-feature | `domain/ports.ts` and `state/ports.tsx` → `application/ports/`; `state/` → `application/`; `ui/` → `api/<capability>/`; `routes/*` → `api/<capability>/<Name>Route.tsx`; `routes/_layout.tsx` → `di/<Feature>Layout.tsx`; `data/` → `infrastructure/`; `domain/`, `di/`, `testing/` stay; a sub-feature's folders become capability folders of the feature's layers; names older than the rings: `contracts/`, `use-cases/`, `lib/` → `domain/`; `hooks/`, `integration/` → `application/`; `fixtures/` → `testing/` |
| `ts-lib` | `ports/`, `core/`, `adapters/`, `ui/`, the design system's `atoms/`, `molecules/`, `organisms/`, `testing/` | `ports/` → `application/ports/`; `core/` → `domain/` (pure) or `application/` (takes ports, React hooks); `adapters/` → `infrastructure/`; `ui/` and the design system tiers → `api/` |
| `ts-tool` | `core/`, `adapters/`, `ui/` (pages), the hook runtime's `guards/`, `hooks/` and `dispatch.mjs`, entry files with logic | `core/` → `domain/` and `application/`; `adapters/` → `infrastructure/`; `ui/` and the hook entries → `api/`; the guard decisions → `domain/`; `dispatch.mjs` and entry wiring → `di/`; the entry file → one line |
| `ts-app` | `app/` (route files and the root `_layout.tsx` wiring), `lib/` (platform shims, logger, tracing) | `app/` stays (expo-router), each file one line; the root wiring and the logger install → `di/`; the shims → `infrastructure/` |
| Python (the fuzzer) | `domain/`, `application/` (with `ports.py`), `infrastructure/`, the verbs in `__main__.py`, `tests/` | `ports.py` → `application/ports/`; the verbs → `api/`; wiring → `di/`; doubles → `testing/`; `__main__.py` → one line |

Order (from issue 131's ring audit): the role crate and the TypeScript role library first; then `clis/pipeline` (the `wf ci plan` slice of section 2, then the other files by role); the other `rust-cli` crates once the checks hold for `pipeline`; the `rust-service` crate pairs (`di/` is new for them); the db-packages (ports only); `db-ts`; the `ts-feature` packages one at a time, leetcode first as the reference; `ts-lib`; `ts-tool`; the Python fuzzer; the app last. A package type's manifest entry changes in the same commit as the first package of that type that moves (see the checklist).

## 7. Migration checklist

What the rename needs in the checks. This doc changes no code and no manifest; each item lands with the package moves it serves.

### A. `clis/pipeline/data/package-types.json`

1. **`rings`**, one edge set for every type, cut to the layers the type has:
   `domain: []`, `application: ["domain"]`, `api: ["application", "domain"]`, `infrastructure: ["application/ports", "domain"]`, `di: ["domain", "application", "api", "infrastructure"]`, `testing: ["domain", "application", "api", "infrastructure"]`.
   - `rust-service`, `rust-cli`, `ts-feature`, `ts-tool`: all six.
   - `rust-lib`, `db-package`: `domain`, `application`, `infrastructure`, `testing` (the role crate adds `api` and `di` through `dirs` in its arch table).
   - `ts-lib`: `domain`, `application`, `api`, `infrastructure`, `testing` (`@lib/app-di` adds `di` through `dirs`).
   - `db-ts`: `domain`, `testing`. `ts-app`: `di`, `infrastructure`. `config`: none.
   - A `/` in an edge (`application/ports`) is new: the layout check, the depcruise generator and the ast-grep generator read it as "this sub-folder of that layer only".
2. **`ringTests`**: `domain` unit, `application` unit, `infrastructure` contract, `api` flow, `di` flow. Drop `bin`, `data`, `state`, `ui`, `routes`, `core`, `adapters`, `ports`, `schema`.
3. **`ringTrigger`** (`ts-feature`): unit `domain: [domain]`, `application: [application, domain]`, `infrastructure: [infrastructure, domain]`, `api: [api, application, domain]`, `di: [di, infrastructure, application, domain]`; flow `api: [api, di]`, `di: [api, di]`. **`unitOnlyRings`**: `domain`, `application`, `infrastructure`.
4. **`requiredAnyOf`** lists the type's layers. **`allowedRoot`**: `rust-service` drops `compose.rs` and `ports.rs` (keeps `lib.rs`, `main.rs`); `rust-lib` drops `bin`; `rust-cli` gets `["lib.rs", "main.rs"]` in place of `*`, and `ringContent.rootDirs` drops `bin`.
5. **`ringContent`**:
   - Rust: add `api` (`holds`: the transport; `forbidUse`: the I/O crates except its own transport) and `di` (`holds`: configuration, adapters built, bindings).
   - `ts-feature`: `tsx` → `infrastructure`, `application`, `api`, `di`, `testing`; `io` → `infrastructure` only (the leetcode stores that read AsyncStorage get a storage port).
   - `exclusiveTo`: one entry per layer naming its roles (section E, rule 1), next to the SeaORM entry. An entry gets `rings` (a list) where a role may sit in two layers: a port's implementation is allowed in `infrastructure` and `testing`.
6. **`lsLint`**: the `.dir` regexes list the six names (`rust-service`: `(src|domain|application|api|infrastructure|di|testing)`, its `.rs` root `(lib|main)`; `rust-lib`: no `bin`); `wf check --layout --write` re-renders `.ls-lint.yml`.
7. **`crateSurfaces`**: today only `ci-store` and `perf-store` keep consumers out of `infrastructure`. Generalise it to the between-packages rule: no crate names another crate's `api`, `infrastructure` or `di`.
8. **`generated`**: add the role rules of section E, rename the entries whose rule files are renamed in section C, and widen `no-trait-in-layer` from `rust-service` to every Rust type, over `domain`, `api` and `di`.
9. The check has no exception list, so a type's manifest change and its packages' moves land in one commit.

### B. dependency-cruiser presets (`frontend/feature-kit/depcruise.presets.cts`)

1. The `rings` and `ring-content` regions regenerate from the manifest (`wf check --layout --write`).
2. `tsFeature`: the "every module sits in a ring" list becomes the six names; the `subFeatures` pattern `(domain|data|state|ui)` becomes the layer names; `only-di-reads-app-di` lists `domain`, `application`, `api`, `infrastructure`; `query-library-only-in-state-and-di` becomes `query-library-only-in-application-and-di`; `io-library-only-in-data` becomes `io-library-only-in-infrastructure`; `tsx-only-in-ui-routes-di-testing` lists the new `tsx` layers; `domain-pulls-no-react` and `domain-pulls-no-node` stay.
3. New `tsFeature` rules: `infrastructure-imports-only-ports` (from `infrastructure/` to `application/` outside `application/ports/`), `api-imports-no-infrastructure`, `only-di-imports-the-container` (nothing but `di/` and `testing/` imports a feature's container).
4. `appShell`: `shell-uses-feature-barrels-only` lets the app reach a feature's barrel, its `api/**/*Route.tsx` modules, `di/<Feature>Layout` and `testing` only; every other file under `domain`, `application`, `api`, `infrastructure` and `di` is forbidden.
5. `hexagonal` (`ts-lib`): its options `core`, `ports`, `adapters` become `domain`, `application` with `application/ports`, `infrastructure`; the rules `core-imports-core-and-ports`, `ports-import-core`, `adapters-import-core-and-ports`, `core-no-node` and `only-adapters-import-libraries` are renamed to the layers they guard.
6. `component`: its `where` option maps `api/atoms`, `api/molecules`, `api/organisms` and `domain/` (theme tokens). `pure` and `contractsPackage`: the root folder becomes `domain`.
7. The app's config (`frontend/mla-tamagui/.dependency-cruiser.cts`), the feature map (`frontend/mla-tamagui/features/feature-map.cts`) and the `widgets`/`subFeatures` options of each feature package follow; each `.dependency-cruiser-known-violations.json` (20 today) is regenerated by the move that changes its paths, and only shrinks after it.

### C. ast-grep rules (`backend/arch-rules/`, `backend/arch-utils/`, `clis/arch-rules/`)

1. The direction rules already use the new names (`domain-*`, `application-*`, `api-*`, `infrastructure-*`); their `files` globs regenerate once `rust-cli` has the layers, so they start to cover the 44 `clis/*` crates.
2. Add the `di` layer: a util `names-di.yml` beside `names-api.yml`, and rules `api-does-not-use-di`, `infrastructure-does-not-use-di`, `application-does-not-reach-outward` extended to name `api` and `di`.
3. Narrow infrastructure: `infrastructure-names-only-ports-of-application` (an `infrastructure` file names `application::ports` and nothing else under `application`).
4. Delete with their last user: `names-adapters.yml` (the old single-hexagon layer), `core-crate-does-no-io.yml`, `contract-crate-does-no-io.yml` and `clis/arch-rules/core-does-no-io.yml` (flat crates; once their files sit in `domain/`, `inner-rings-do-no-io` covers them) and the `flat` and `kernel` arch options they read.
5. The generator: `clis/pipeline-architecture/src/domain/ast_forbid.rs` merges every `exclusiveTo` entry into one rule today. It needs `exclusive: "<layer>"` to render one layer's entry, and a node kind for "`impl` of a trait with this name" (`impl_item` with a `trait` field), not only identifiers. `clis/pipeline-architecture/src/domain/ast_globs.rs` needs nothing new: `allTypes` with `skipRings: ["<layer>"]` already gives "every file outside this layer".

### D. `wf check --layout` and the Nx targets

1. `clis/pipeline-architecture/src/infrastructure/layout.rs` reads ring names from the manifest. Two places name a ring: the `flowPlacement` message and its doc comment (`belongs in ui/` becomes `belongs in api/`).
2. Each in-app feature's `project.json`: `test:flow:ui` and `test:flow:routes` → `test:flow:api`, with their `ring:<name>` tags (lint and unit tests have no target per ring since 2026-12-30). The `layers` and `triggers` passes check this.
3. Feature packages: `package.json` `exports` map `./routes/*` to `./src/api/*Route.tsx` (a pattern's `*` may hold a `/`, so `./routes/threads/Thread` resolves to `api/threads/ThreadRoute.tsx`), and the container export becomes the layout's.
4. New passes, one per static rule of section E: `roles`, `ports`, `bindings`, `entry`. Each lands with the moves that make the whole repo pass it.

### E. Static rules that enforce the roles at the root

1. **Each role is exclusive to its layer.**
   - Rust: one generated ast-grep rule per layer (for example `application-roles-stay-in-application.yml`), from `exclusiveTo`: an `impl` of a role trait in a file outside its layer fails. Domain: `ValueObject`, `Identifier`, `Entity`, `AggregateRoot`, `DomainEvent`, `DomainError`, `Factory`, `Specification`. Application: `Message`, `Command`, `Query`, `ReadModel`, `Handler`, `EventHandler`, and the declaration of a trait that extends `Repository`, `Gateway`, `EventPublisher`, `Clock` or `IdGenerator` (in `application/ports/` only). API: `Controller`, `Presenter`, `Guard`, `Interceptor`. Infrastructure: `Adapter`, `Mapper`, `Driver`, the SeaORM names; an `impl` of a port trait in `infrastructure` or `testing` only. DI: `Config`, `Module::bind`, `Module::default`. Testing: `Double`, `Contract`, `Builder`. The role crate itself is excluded.
   - TypeScript: an ast-grep rule per layer over `.ts` and `.tsx`: a declaration typed with a role type (`: Handler<`, `satisfies Controller<`, a factory returning `Adapter<`) outside its layer fails; dependency-cruiser keeps each layer's entry of the role library to its layer.
   - Python: the layer check of `wf fuzzer check-code` (`clis/fuzzer/infrastructure/code_checks.py`) fails a class that implements a port `Protocol` outside `infrastructure/` and `testing/`.
2. **Every public type plays a role** (pass `roles`): each `pub struct`, `pub enum` and `pub trait` in a layer file has an `impl` of one role of that layer, is a trait in `application/ports/`, or (a domain service) the file exports only free `pub fn`s. TypeScript: each export of a layer file is typed with a role of that layer, is a React component in `api/`, or is a pure function in `domain/`. A finding names the file and the layer's role list.
3. **Every port has an adapter and a double** (pass `ports`): each trait or type in `application/ports/` has at least one implementation in `infrastructure/` (of its package, or of the package whose `di/` binds it), one `Double` in `testing/`, and a `Contract` for that port that a test runs against both (`verify::<XContract, _>` in Rust, `verify(xContract, …)` in TypeScript).
4. **Every controller is bound in `di/`** (pass `bindings`): each `impl Controller` (Rust) or `Controller<…>` (TypeScript) is the first argument of a `.bind(` in the package's `di/`; every `*Route` module in a feature's `api/` is re-exported by exactly one file under the app's `app/` folder. The dispatcher and `wf`'s help are built from the module, so an unbound verb neither runs nor shows.
5. **Entry files only call `di`** (pass `entry`): `main.rs`, a tool's `index.ts`, `__main__.py` and each `app/` route file hold one call, mount or re-export.

### F. Docs and instructions that follow the code

- [`hexagonal-architecture-by-package-type.md`](hexagonal-architecture-by-package-type.md): the ring content and tests-per-ring tables use today's ring names; each row is renamed with the manifest change of its type.
- The always-on root instructions (`.agents/instructions/root.md`, rendered into `CLAUDE.md`) list a feature's rings by their old names; the line changes when the first `ts-feature` moves (owner edit, because of the byte budget).
- `.agents/instructions/frontend/mla-tamagui/features.md` (layout, ports context, feature flags) and [`docs/solutions/testing/flow-tests-mount-whole-routes.md`](../testing/flow-tests-mount-whole-routes.md) change with the first feature that moves.
- [`package-shapes.md`](package-shapes.md) regenerates with the manifest.

## Open points for the owner

These are choices this doc makes that the 17 Dec decision did not spell out:

1. A query is named verb + noun (`PlanShards`, `CountShards`), as in the compiled sketch; the read model is the noun (`ShardPlan`). The roles table before this doc said "a query is a noun".
2. A feature's route modules sit in their capability folder as `<Name>Route.tsx` (exported as `./routes/*`), and the layout that mounts the container sits in `di/`, because mounting the container is wiring. The other choice is in section 5, under the `ts-feature` tree.
3. A crate's thin test binary becomes its `src/main.rs`, one line like every entry file.
4. In TypeScript, `application/` holds React hooks and zustand stores, and a store persists through a storage port.
5. A `db-ts` package's Zod schemas sit in `domain/`: a record is a value object, and its schema is the parser.
6. A port needs no marker trait: any trait in `application/ports/` is one.
7. The rust-service crate pair stays a pair (`core` and `service` crates), with `di/` in the service crate.
