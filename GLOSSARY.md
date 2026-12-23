# Mobile learning

The landscape reader lets learners follow an algorithm through different presentations of the same solution. The [project concepts](CONCEPTS.md) cover the wider system.

## Language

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

A continuation of a **problem conversation** from an earlier turn. The two paths share that turn and everything before it.

### Solutions and explanations

**Solution version**

A particular revision of a **solution**. A rewrite creates a new revision, while a worked trace can refer to the same revision as an earlier **explanation entry**.

**Explanation**

The ordered account of a **problem**, its approaches and the answers to the learner’s **follow-up questions**.
_Avoid_ separate solution brief, answer history

**Explanation entry**

One numbered position in **Explanation** on the active path. It describes a generated **solution** or answers a **follow-up question** about a particular **solution version**.

**Follow-up question**

A learner’s question or requested change about an existing **problem**, **solution** or **algorithm step**.

**Unread answer**

A completed response to a **follow-up question** whose **explanation entry** the learner has yet to open.
_Avoid_ waiting answer

**Problem history**

The collection of distinct **problems** the learner can revisit, each with its own **Explanation** and **reader state**.

### Reading state

**Reader state**

The selected **explanation entry**, **solution version**, **code view**, layout and **reading anchor** a learner can return to together.

**Code view**

A presentation of a **solution version** in Python 3 or **structured pseudocode**.

**Code focus**

The **algorithm step** or related steps that explain an approach, an optimization or an answer to a **follow-up question**.

**Focus**

A reading mode that shows the **code focus** with enough surrounding code to interpret it.

**Full code**

A reading mode that shows the complete **code view** of the selected **solution version**, including the **code focus**.

**Structured pseudocode**

A language-independent description of a **solution** with explicit block boundaries, assignments and control flow. It preserves the operations and edge cases that distinguish the solution.

**Algorithm step**

A logical operation that can occupy different numbers of lines in different **code views**. Attaching the smaller tree to the larger one is a step in Union-Find.

**Reading anchor**

The first fully visible source line and the corresponding **algorithm step**. It identifies the reader’s place when the **code view** or layout changes.

**Column layout**

A division of a **code view** into consecutive columns, read top to bottom and then left to right. A single column is a continuous document.

**Visual indentation**

The visible spacing between levels of nesting. Changing it leaves the underlying **solution** intact.

**Minimap**

An overview of the whole **solution** that marks the visible region and lets the reader jump between regions.

**Fit Solution**

A temporary **column layout** for seeing the entire **solution** at once. The previous layout and **reading anchor** remain available on exit.

**Personal defaults**

The reader’s chosen starting preferences for a **solution** they have never opened.
