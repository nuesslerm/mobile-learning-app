# Mobile learning

The landscape reader lets learners follow an algorithm through different presentations of the same solution. The [project concepts](CONCEPTS.md) cover the wider system.

## Language

**Design system**

The contract every **skin** fulfils for the components in the **showcase**. There is one design system and several skins.

**Showcase**

The catalogue that presents each **design system** component on its own, in every **skin**.

**Showcase state**

One named appearance of a **showcase** item (for example default, pressed, disabled). Each item declares a finite list of them.

**Figma library**

The Figma components generated from the **showcase**: one component per item, with a variant per **skin** and **showcase state**. Code is its source; nobody edits it by hand.

**Exploration area**

The part of the Figma file where screens are composed from **Figma library** components and token-bound layout frames, rather than generated from code.

**Web render**

The app's web export showing one **showcase** item in one **showcase state**, alone on a bare page at its natural size. It is the reference a **Figma library** component is compared with.

### Problems and conversations

**Problem**

The task the learner wants to solve, including its inputs, expected result and constraints. A problem can have several **solutions**.

**Solution**

One implementation of an approach to a **problem**. Two approaches to the same problem are different solutions, even when they produce the same result.

**Captured solution**

An implementation visible in a learner’s screenshot, including an incomplete or incorrect attempt. It stays distinct from generated **solutions**.

**Problem conversation**

The original discussion of one **problem** and all its **conversation forks**.

**Conversation fork**

An alternative continuation of a **problem conversation** from a **branch point**. Original and each numbered fork share the preceding discussion and keep their own later answers and reading positions.

**Branch point**

The **explanation entry** from which a **conversation fork** starts. The first distinct answer comes one position later.

**Capture context**

The **problem**, conversation path and selected **explanation entry** to which incoming screenshots belong. A new **problem** begins with no prior evidence, while a **conversation fork** inherits evidence through its **branch point**.

### Solutions and explanations

**Solution version**

A particular revision of a **solution**. A rewrite creates a new revision, while a worked trace can refer to the same revision as an earlier **explanation entry**.

**Explanation**

The ordered account of a **problem**, its approaches and the answers to the learner’s **follow-up questions**.
_Avoid_ separate solution brief, answer history

**Explanation entry**

One numbered position in **Explanation** on the active path. It connects the **problem**, an optimization question or a **follow-up question** to an answer, a **worked example** and the **code focus** of a **solution version**.

**Naive solution**

The first generated **solution** to a **problem**. Its straightforward approach provides the baseline for comparing the work saved by later **solutions**.

**Worked example**

A concrete input and the intermediate values or choices that show why the answer to an **explanation entry** holds. A worked trace follows those values through successive **algorithm steps**.

**Follow-up question**

A learner’s question or requested change about an existing **problem**, **solution** or **algorithm step**.

**Unread answer**

A completed answer to a **follow-up question** that the learner has yet to open.

**Follow-up capture count**

The number of distinct follow-up screenshots successfully processed on the current path since its start. Opening an **explanation entry** changes its read status but leaves this count intact.
_Avoid_ unread count, entry total

**Problem history**

The collection of **problems** a learner can revisit in **Explanation**. Each problem groups its original discussion and **conversation forks**, each with its own saved place.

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

A miniature overview of the selected **solution version** in its current **code view**. It locates the visible region within the code and provides a way to move the **reading anchor**.

**Minimap jump**

A move to a region of the current code that preserves the **explanation entry** and its **code focus**. When the region already fits on screen, the jump can simply indicate its location.

**Auto columns**

A choice of **column layout** based on how much code fits with the current **reading preferences**. It uses the same margins and text settings as choosing that column count manually.

**Personal defaults**

The **reading preferences** a learner chooses as the starting point for each unseen **solution**.
