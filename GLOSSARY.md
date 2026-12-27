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

A continuation of a **problem conversation** from an earlier turn. The two paths share that turn and everything before it. Each keeps its own later answers and reading position under the same **problem**. Original and numbered forks such as Fork 1 have stable labels within that problem. The initiating question describes the fork and the number identifies it.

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

A completed response to a **follow-up question** whose **explanation entry** the learner has yet to open.
_Avoid_ waiting answer

**Problem history**

The selector in **Explanation** with one row per **problem**. An inactive problem with forks expands in place before selection. Its expanded title restores the last active path and entry. Each branch card resumes its own **conversation fork** or the original discussion. The split button shows the next question number alongside the fork icon. A fork icon replaces the History clock while reading a fork. History groups Original and each fork under their shared questions and marks the current position.

### Reading state

**Reader state**

The selected **explanation entry**, **solution version**, **code view**, choice of **Focus** or **Full code**, layout and **reading anchor** a learner can return to together.

**Reading preferences**

The learner’s choices for the **code view**, typography, **visual indentation**, **comment density** and **column layout** of a **solution**.

**Code view**

A presentation of a **solution version** in Python 3 or **structured pseudocode**.

**Comment density**

The amount of explanation accompanying the operations of a **solution version**. A **follow-up question** can add context to an **algorithm step** while the underlying solution stays the same.

**Code focus**

The **algorithm steps** that support the answer in one **explanation entry**. Two entries about the same **solution version** can focus on different steps.

**Focus**

A reading mode that shows the **code focus** with enough surrounding code to interpret it.

**Full code**

A reading mode that shows the complete **code view** of the selected **solution version**, with the **code focus** still highlighted.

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

A miniature overview of the selected **solution version** in its current **code view**. It locates the visible region within the code and provides a way to move the **reading anchor**.

**Minimap jump**

A move to a region of the current code that preserves the **explanation entry** and its **code focus**. When the region already fits on screen, the jump can simply indicate its location.

**Auto columns**

A choice of **column layout** based on how much code fits with the current **reading preferences**. It uses the same margins and text settings as choosing that column count manually.

**Personal defaults**

The **reading preferences** a learner chooses as the starting point for each unseen **solution**.
