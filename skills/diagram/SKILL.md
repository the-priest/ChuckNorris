---
name: diagram
description: "Draw how something works: flowcharts, sequences, architecture, org charts, timelines and mind maps with Mermaid, Graphviz or SVG, readable at a glance. Use when words alone don't explain it."
license: MIT
metadata:
  title: Diagrams and flowcharts
  group: write
  credit: Chuck
  files: "*.mmd, *.puml, *.dot"
  when: "diagram/diagrams/flowchart/flow chart/flowcharts/sequence diagram/mermaid/graphviz/plantuml/org chart/organigram/mind map/mindmap/gantt/swimlane/erd/entity relationship diagram/decision tree diagram, draw/sketch/visualize/visualise + process/workflow/architecture/how it works/flow/steps/dependencies"
---

# Diagrams

(Numbers as a picture: ```skill charts```.)

**One question for each picture.** "What happens after an order?" and "which servers are there?" are two pictures.

| Question | Kind |
|---|---|
| What comes after what, with decisions? | Flowchart |
| Who says what to whom, in which order? | Sequence |
| What does it consist of, who talks to whom? | Boxes and arrows, from the whole into the part |
| In which state can it be? | States |
| Which data belong together? | Entities |
| When what? | Timeline, Gantt |
| What belongs to the subject? | Mind map, tree |

## So that one understands it

- **At most 9 boxes**, better 6. More: put some together, second picture for the inside.
- One direction (left to right, or down). The usual way straight and strong, exceptions to the side and pale.
- Boxes: nouns; arrows: **verbs** ("orders", "answers with"). An arrow without a word is a riddle.
- Decision: a real question, all ways written on (yes, no). Exactly one beginning, every way ends.
- Colour for one thing only (e.g. what is new), and never colour alone.
- The words the readers use.

## Make it

Mermaid, where it is shown by itself (GitHub, GitLab, Obsidian, many wikis):

```mermaid
flowchart LR
  A[Order arrives] --> B{In stock?}
  B -- yes --> C[Pack] --> D([Sent])
  B -- no --> E[Order from maker] --> C
```

Graphviz (`dot -Tsvg`) when there are many edges: it places them best. `subgraph cluster_x` puts things together, `rank=same` puts them side by side. D2 for pretty ones. By hand as SVG when it is to look good on a slide: grid of 20, same sizes, lines only horizontal and vertical.

From code or a database: read it, don't guess; each box must exist. Afterwards say what you left out.

**Look at it**: `mmdc -i a.mmd -o a.png` or ```draw```, then ```look```: crossing lines (change the order of boxes), cut words, too small on a phone? Show it to somebody without a word: what do they say it is? Beside it one sentence that says what one is to see.

Keep the source with the picture, so that it can be changed.
