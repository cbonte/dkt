//! The diagram sources of the tests of the drawings.

/// A chain of 4 nodes.
pub(super) const CHAIN: &str = "graph LR\n A[One] --> B[Two words] --> C[x] --> D[The last step]\n";

/// A decision whose 2 branches lead to chains of different lengths.
pub(super) const DECISION: &str =
    "graph TD\n D{Go?} -->|yes| A[Done]\n D -->|no| B[Next step]\n B --> C[Last step]\n";

/// A wide node with a single successor.
pub(super) const SUCCESSOR: &str =
    "graph TD\n A[A rather long first step] --> B[Go]\n B --> C[x]\n";

/// A main path and 2 side branches that meet again off it.
pub(super) const SIDE_MERGE: &str =
    "graph TD\n R --> A[Left] & B[Right] & P\n P --> Q --> W\n A --> M[Merge]\n B --> M\n";

/// A main path and a side branch that meets it again.
pub(super) const MAIN_MERGE: &str =
    "graph TD\n R --> A[Side] & B[Main]\n B --> C[Next] --> M[Merge]\n A --> M\n";

/// A fork of 3 that meets again in a target wider than the 3.
pub(super) const WIDE_TARGET: &str = "graph TD\n R[Start] --> A[one] & B[two] & C[three]\n \
    A --> T[Atargetwiderthanits3parentstogetherareveryverywide]\n B --> T\n C --> T\n";

/// A fork of 5 with 2 branches that meet again.
pub(super) const FORK_OF_5: &str = "graph TD\n R[Start] --> A[one] & B[two] & C[three] & D[four] & E[five]\n A --> F[x]\n E --> F\n C --> G[y]\n";

/// A fan out of 3 that meets again, with an edge back to the source.
pub(super) const CYCLE: &str = "graph LR\n A --> B & C & D\n B --> E\n C --> E\n D --> A\n";

/// A solid edge and 2 dotted ones out of 1 node.
pub(super) const SOLID: &str =
    "flowchart TD\n A[Start] --> B[Next step]\n A -.-> C[Error]\n A -.-> D[Late]\n";

/// A single edge with a short label.
pub(super) const SHORT_LABEL: &str = "graph LR\n A -->|ok| B\n";

/// An entity relation.
pub(super) const ENTITY: &str = "erDiagram\n  USER ||--o{ POST : writes\n";
