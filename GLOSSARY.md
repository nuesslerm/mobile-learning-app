# Mobile learning

The landscape reader lets learners follow an algorithm through different presentations of the same solution. The [project concepts](CONCEPTS.md) cover the wider system.

## Language

**Problem**

The task the learner wants to solve, including its inputs, expected result and constraints. A problem can have several **solutions**.

**Solution**

One implementation of an approach to a **problem**. Two approaches to the same problem are different solutions, even when they produce the same result.

**Code view**

A presentation of a **solution** in Python 3 or **structured pseudocode**. An explanation accompanies a view and may describe a single step or the entire solution.

**Solution brief**

An explanation of how a **solution** solves the **problem**, why its approach works and how its time and space requirements grow.

**Follow-up question**

A learner’s question about an existing **problem**, **solution** or **algorithm step**.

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
