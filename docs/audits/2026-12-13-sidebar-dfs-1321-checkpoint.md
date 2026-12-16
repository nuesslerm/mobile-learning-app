# Sidebar DFS checkpoint at 1,321 replay fingerprints

The archive stores the latest screenshot for each fingerprint and theme and keeps identical WebP files once. SQLite records the ordered paths, their screen fingerprints, and the hierarchy and screenshot references. [Issue #130](https://github.com/nuesslerm/mobile-learning-app/issues/130)

| Measurement | Value |
| --- | ---: |
| Distinct replay fingerprints | 1,321 |
| Fingerprint and theme combinations | 2,019 |
| Distinct WebP files | 1,497 |
| SQLite screenshot references | 2,253 |
| Indexed path steps | 135,744 |
| Recording receipts | 192 |
| Screenshot tar bytes | 131,450,880 (125.36 MiB) |

Local verification resolved screenshot and hierarchy records at both ends of all 135,744 indexed steps. The screenshot tar SHA-256 is `0998f5ef3e961b3196af7a7208c0fbaf35000588f2aefb4e2b17e6c3da48b2eb`. The 215,785,472-byte SQLite index compresses to 17,690,427 bytes. The frontier remains active.
