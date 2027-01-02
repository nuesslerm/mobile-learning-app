# Mobile learning

The landscape reader lets learners follow an algorithm through different presentations of the same solution. The [project concepts](CONCEPTS.md) cover the wider system.

## Language

**Design system**

The contract every **skin** fulfils for the components in the **showcase**. There is one design system and several skins.

**Showcase**

The catalogue that presents each **design system** component on its own, in every **skin**.

**Showcase state**

One named appearance of a **showcase** item (for example default, pressed, disabled). Each item declares a finite list of them.

**Design library**

The components drawn from the **showcase** in a design tool: one component per item, with a variant per **skin** and **showcase state**. Code is its source; nobody edits it by hand.
_Avoid_: Figma library

**Library file**

The published design file that holds the **design library** and nothing else. Other design files use its components instead of copies.

**Skin page**

A page of the **library file** that shows every component in one **skin**.

**Compare page**

A page of the **library file** that shows every component in all **skins** side by side.

**Exploration area**

A design file's pages where screens are composed from **design library** components and token-bound layout frames, rather than generated from code.

**Screen rebuild**

A **screen state** composed in the **exploration area** from **design library** components and layout frames so that it mirrors the app as it is. It may be redrawn at any time.

**Design draft**

A copy of a **screen rebuild** in which a new design is tried. Only its author changes it; nothing redraws it. A part no component can express counts as not built yet.

**Web render**

The app's web export showing one **showcase** item in one **showcase state**, alone on a bare page at its natural size. It is the reference a **design library** component is compared with.

### Screens

**Screen state**

One named way a route can look: its base view, or a view the code picks on a condition such as loading, empty or failed.
_Avoid_: Screen fingerprint, page state

**Chart**

The map of routes, **screen states** and the actions between them, read from the app's source without opening a device.
_Avoid_: Interaction map

**Screen list**

The ranked **screen states** the **chart** selects for capture, each with the path that reaches it.

**Scenario**

A named set of prepared data a feature can start with, so that a chosen **screen state** can be opened on purpose.

**App screens file**

The generated design file that shows each **screen state** of the **screen list** in every **skin**, as the phone shows it and as the browser shows it.

### Model selection

**Subscription**

A paid plan that gives access to a set of models, either at a flat rate or by use.
_Avoid_: Pool, provider

**Job type**

The kind of work a model is asked to do, such as writing a unit, judging a text or judging an image.
_Avoid_: Shape

**Entry test**

The fixed tasks a model must pass before it is given work of one **job type**.

**Model table**

Every model our **subscriptions** offer, with what it can take in, what it costs and the **job types** whose **entry test** it passed.
_Avoid_: Model ladder

### Observability and evaluation

**Observability contract**

The shared meaning of a recorded event or measurement, including which facts it carries, their units and how sensitive they are.

**Model invocation**

One request to a particular model, including its outcome even if it produces no answer. A single learner action can lead to several invocations.

**Prompt revision**

A particular version of the instructions and template used to prepare a **model invocation**. Different inputs can use the same revision.

**Prompt registry**

The catalogue of **prompt revisions**, the inputs each expects and the form its answer should take.

**Evaluation case**

An input or sequence of inputs together with the criteria for judging the result. A follow-up can depend on an earlier step in the same case.

**Evaluation dataset**

A collection of **evaluation cases** used to compare results under the same conditions.

**Experiment**

A comparison of candidate configurations on an **evaluation dataset**. It can cover one stage or the whole process from input to delivered answer.

**Experiment candidate**

One configuration being evaluated, including the model, reasoning effort and **prompt revision** used at each stage under test.

**Trial**

One execution of an **experiment candidate** on one **evaluation case** under specified input conditions. A trial can include multiple **model invocations** and follow-up steps.

**Reader benchmark**

A group of **Reader tests** for one named change at a particular revision on one device type.

**Reader test**

One attempt at a problem under a particular configuration. The initial **Reader submission** and its follow-ups belong to the same test.

**Reader submission**

One step in a **Reader test** where the learner supplies new input. A submission can trigger several **model invocations** and has its own outcome.

**Timing target**

A point at which to measure whether a result is available. Missing a timing target leaves the **trial** running.

**Deadline**

A time limit that stops unfinished work. A result interrupted at a deadline has no observed completion time.

**Held-out case**

An **evaluation case** kept out of the examples and feedback used to refine a candidate. It checks how well the candidate handles an unfamiliar input.

### Problems and conversations

**Problem**

The task the learner wants to solve, including its inputs, expected result and constraints. A problem can have several **solutions**.

**Solution**

One implementation of an approach to a **problem**. Two approaches to the same problem are different solutions, even when they produce the same result.

**Captured solution**

An implementation the learner supplies in a capture, including an incomplete or incorrect attempt. It stays distinct from generated **solutions**.

**Problem conversation**

The original discussion of one **problem** and all its **conversation forks** and **optimization forks**, including forks of forks.

**Chat thread**

A saved discussion the learner can reopen and continue in RCA chat. A thread about a **problem** shares its questions, answers and sources with the reader.

**Conversation fork**

A discussion that continues from a selected **explanation entry** with a different question. It inherits the discussion through the **branch point** and keeps its own later answers. A fork can itself have forks.

**Branch point**

The **explanation entry** where a **problem conversation** branches. A new question continues from this entry. An **optimization fork** offers another way to answer it.

**Capture action**

The learner’s choice of how a capture relates to the current **problem**. **New problem** starts fresh, **New question** branches from the selected answer and **Follow-up** continues from it with a question or additional evidence.

**Capture source**

Where a learner gets material for a **problem** or **follow-up question**. The desktop shortcut supplies **desktop captures**. The microphone, camera, photo library and clipboard belong to the device running the reader.

**Capture context**

The **problem**, conversation path, selected **explanation entry** and **solution version** to which an incoming capture belongs. A new **problem** begins with no prior evidence, while a **conversation fork** inherits evidence through its **branch point**.

**Active capture context**

The shared **capture context** that receives a **desktop capture** when the learner has not chosen another destination for it.

**Active window**

The window the learner is viewing and using when they press the desktop shortcut. It identifies the source of the material. The **active capture context** identifies where that material belongs.

**Desktop capture**

Material the learner sends from the **active window** with one use of a desktop shortcut. It can include **accessibility text**, a **desktop screenshot** or both. The reader’s Screenshot hint leaves the destination unchanged.

**Hybrid capture**

A single **desktop capture** combining **accessibility text** and a **desktop screenshot** from the same browser document in response to one shortcut press. The document may change between the two observations.

**Accessibility text**

The text and structure an application exposes to assistive technology for the **active window**. In a browser this is the active page. It can include offscreen content and omit information drawn in a diagram.

**Desktop screenshot**

An image of the **active window**, including when the learner is working outside a browser. It preserves the spatial relationships between text, code and diagrams at that moment.

### Solutions and explanations

**Solution version**

A particular revision of a **solution**. A rewrite creates a new revision, while a worked trace can refer to the same revision as an earlier **explanation entry**.

**Explanation**

The ordered account of a **problem**, its approaches and the answers to the learner’s **follow-up questions**.
_Avoid_ separate solution brief, answer history

**Explanation entry**

One question and its answer on a path through **Explanation**. It connects the initial **problem** or a **follow-up question** to a **worked example** and the **code focus** of a **solution version**.

**Answer revision**

A correction or refinement of an answer to the same question as new evidence arrives. It can change the explanation while keeping the same **solution version**. Earlier revisions remain available through **Sources**.

**Naive solution**

The straightforward first **solution** to a **problem**. It establishes a baseline for comparing the work saved by other approaches.

**Optimization fork**

An alternative **solution** to the same question at the same position in **Explanation**. Saving parent links instead of copying entire paths is an optimization fork for Word Ladder II.

**Base answer**

The first answer to a question using the approach the learner started from. A new **problem** starts with the **naive solution**. A follow-up can start from an already optimized solution.

**Worked example**

A concrete input and the intermediate values or choices that show why the answer to an **explanation entry** holds. A worked trace follows those values through successive **algorithm steps**.

**Follow-up question**

A learner’s question or requested change about an existing **problem**, **solution** or **algorithm step**.

**Unread answer**

A completed answer to a **follow-up question** the learner has yet to open in any of its approaches. Reading an **optimization fork** also counts as reading that answer.

**Follow-up capture count**

The number of follow-up captures that add distinct evidence on a path. A **hybrid capture** can add at most one. Repeating the same information in another format adds none. A spoken question can yield an answer without adding a desktop capture.
_Avoid_ unread count, entry total

**Problem history**

The **problems** the learner can revisit, with each discussion organized by question and its **conversation forks** and **optimization forks**. Each path retains its own place.

**Sources**

The evidence behind an **explanation entry**, including the initial capture and any follow-up captures used to answer it.

### Reading state

**Reader state**

The learner’s current **explanation entry**, **solution version**, **reading preferences**, **reading anchor** and choice of **Focus** or **Full code**.

**Reading preferences**

The learner’s choices for the **code view**, typography, **visual indentation**, **comment density**, **comment length**, **import visibility** and **column layout** of a **solution**.

**Code view**

A presentation of a **solution version** in Python 3 or **structured pseudocode**.

**Comment density**

How frequently the **code view** explains **algorithm steps** with comments.

**Comment length**

How much explanation each visible comment gives about an **algorithm step**.

**Import visibility**

Whether a Python **code view** displays the import block or folds it into an omission marker. The underlying **solution version** stays the same.

**Code focus**

The **algorithm steps** that support the answer in one **explanation entry**. Two entries about the same **solution version** can focus on different steps.

**Focus**

A reading mode that shows the selected entry’s **code focus** with enough context to interpret it. The learner’s choice persists as the relevant **algorithm steps** change.

**Full code**

A reading mode that shows all **algorithm steps** with the selected entry’s **code focus** highlighted. **Import visibility** remains independent.

**Structured pseudocode**

A language-independent description of a **solution** with explicit block boundaries, assignments and control flow. It preserves the operations and edge cases that distinguish the solution.

**Algorithm step**

A logical operation that can occupy different numbers of lines in different **code views**. Attaching the smaller tree to the larger one is a step in Union-Find.

**Reading anchor**

The first fully visible source line and the corresponding **algorithm step**. It identifies the reader’s place when the **code view** or layout changes.

**Column layout**

A division of a **code view** into consecutive columns, read top to bottom and then left to right. A single column is a continuous document.

**Column break**

The boundary between the last line of one column and the first line of the next in a **column layout**. A wrapped comment can change where that boundary falls even when the **solution version** stays the same.

**Visual indentation**

The visible spacing between levels of nesting. Changing it leaves the underlying **solution** intact.

**Minimap**

A miniature overview of the code available in the current **code view** and reading mode. Its viewport marks the portion already on screen. Folded steps occupy no navigable space.

**Minimap jump**

A move to a region of the current code that preserves the **explanation entry** and its **code focus**. When the region already fits on screen, the jump can simply indicate its location.

**Auto columns**

A choice of **column layout** based on how much code fits with the current **reading preferences**. It uses the same margins and text settings as choosing that column count manually.

**Personal defaults**

The **reading preferences** a learner chooses as the starting point for each unseen **solution**.

### Device lab

**Device lab session**

An isolated test run in which the app receives prepared inputs. Each session has its own inputs and record of which ones the app used.

**Device input fixture**

A prepared sample of what a device supplies during a test. For example, a recording of “Why does this need a queue?” supplies the microphone input. The transcript and the answer are results of the test.

**Fixture queue**

The ordered inputs for one source in a **device lab session**. A selection of several photos counts as one input.

**Consumed fixture**

A **device input fixture** taken from the **fixture queue** when the app starts a capture. Cancelling leaves it consumed. Retrying delivery reuses the captured data.

### Continuous integration

**Module**

A named part of a package's source code, such as a Rust `mod` or a folder inside a ring. A test file is not a module on its own; it exercises one.

**Target**

One command that runs for a package, or for one **module** of it, with its own inputs and its own cached result. It is the smallest unit CI selects.
_Avoid_: lane, stage, unit

**Job group**

The CI jobs that wait for the same build: `tests` for none, `browser` for the web export, `android` for the EAS update. Each **target** goes to the group whose build it needs.
_Avoid_: lane, stage, shard type

**Runner setup**

The operating system and tools a CI machine must have before a **target** can run. Each **target** declares its own.
_Avoid_: lane, profile, template

**Engine**

The build tool that knows every **target**, what it reads and whether it has already passed. It is replaceable.
_Avoid_: runner, orchestrator
