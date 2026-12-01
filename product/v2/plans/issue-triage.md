# V2 Plan — Open Issue Triage

> Parent: [V2-DeliveryPlan](../V2-DeliveryPlan.md). **Status: PROPOSED — not yet applied.** Snapshot 2026-11-27.

**Mechanism:** milestones `V1-maint`, `V2-S0` … `V2-S7`, `Post-α`, `Post-GA`. `goal:*` labels kept; relabel after D5. Superseded issues are **closed** with a comment naming the replacing stage.

| Bucket | Issues |
|---|---|
| **S0 — CI & green baseline** | 1063, 1062, 1044, 1039, 1046, 1053, 814, 908, 794, 793, 781; flakes 1038/833/790 (dedupe), 1054, 1055, 1051, 958, 757, 746, 979, 976, 815, 756, 688 |
| **V1-maint — security (v0.12.2)** | 1057, 1030, 1058; file: `agent_id:"human"`→Admin, `context_cycle_review` `require_cap`, D27 export fidelity |
| **S0 — dependencies** | 1024 (before V1 cut) |
| **S0 — ratchet & splits** | 693, 970, 963–969, 987, 910, 782 |
| **S1 — audit, vectors, tick** | 1037, 828, 827, 961, 962, 585, 1016, 889, 890, 744, 745 |
| **S3 — identity, onboarding** | 1014, 1020, 960, 1036, 1025, 732, 945, 682, 251 |
| **S4** | 1015, 1013, 1011, 835, 271–274 |
| **S5** | 998, 999, 1000, 1007, 1008 |
| **Post-α (V1 learning/cycle-review freeze)** | 948, 949, 938, 941, 925, 923, 922, 924, 763, 762, 703, 700, 707, 765, 574, 602, 896, 898, 751, 753, 803, 804, 718, 599, 904, 886, 1012, 919, 442, 309, 155 |
| **Close — superseded by V2** | 770, 807, 808, 809, 800, 791 (slug model); 865, 864 (UDS parity); 334, 297, 173 (UDS/daemon); 26, 312 (PCD); 89, 578 (trusted audit, D15); 97 (W2); 34, 899 (INF); 747, 1041 (check vs C22) |
| **Close — won't do / stale** | 4, 17, 29, 42, 70, 71, 93, 118, 144, 202, 206, 211, 224, 253, 257, 291, 319, 326, 348, 353, 363, 370, 405, 406, 428, 510, 526, 532, 538, 564/566, 569, 570, 604, 617, 621, 625, 698, 708, 760, 813, 874, 887, 907, 1002, 1034, 1042, 952, 324, 628, 876, 829, 1047 |

**Review before applying:** won't-do row candidates that may deserve a stage instead — 510 (`context_purge`), 274 (scanner gaps), 907 (contract harness; T1 needs it — likely move to S0).
