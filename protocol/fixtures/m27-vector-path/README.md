# M27 vector path fixtures

Historical pre-v2.5 development snapshot. Use the [CLP v2.5
corpus](../v2.5/README.md) for current conformance and replay commands.

This frozen snapshot covers the experimental `vector_path` capability on
CLP 2.4. The host owns the corpus. Both SDKs vendor identical copies of
`fixtures.json` and `SHA256SUMS` under `fixtures/clp/m27-vector-path/`.
Preserve the exact bytes, including LF line endings.

| Transcript | Behavior under test |
| --- | --- |
| `ring-and-open-curve` | A cubic stroke moves from the hole of a compound ring onto its band. Independent geometry and paint updates preserve the node handle. Overlap queries and enter/leave events distinguish the hole, band and sample rectangle. |
| `corner-alpha-batch` | A batch creates a corner and changes its miter limit through an alias. An RGBA8 image samples the tip with alpha values 127 and 128 at threshold 128. A rejected batch preserves contact. Lowering the limit from 2.25 to 2 bevels the corner and ends contact. |
| `vector-capability-unavailable` | The host grants `scene` and `scene_batch` when `vector_path` is unavailable. The SDK reports the missing capability locally for path creation, updates and batches. An ordinary rectangle completes the command round trip. |

Each transcript runs in a fresh session. The host test supplies its runtime
authentication token and compares actual replies and events from the local
transport and retained scene with the frozen frames. The SDK tests call their
public APIs, compare outgoing frames and check the decoded replies, events and
errors. Their fixture hosts map generated request IDs to transcript IDs. The
`bytes_hex` field represents the payload of a binary frame.
