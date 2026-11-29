# What AutoSmash sends while Smash is running

> **Historical explanation of the diagnostic-only starter.** The starter now also sends read-only fighter observations and an always-on context heartbeat. For current fields, readable labels, protocol versions, and unavailable menu/item data, see [Observation coverage](docs/OBSERVATIONS.md). The diagnostic fields described below remain unchanged; statements below that no game values are sent describe the earlier version only.

## The plain-English version

AutoSmash is currently a **networking and diagnostics starter**, not a tool that reads the match and reports what Kirby (or another fighter) is doing. While the plugin is running, it sends small UDP messages between the Switch and a desktop dashboard on the local network. Those messages tell the dashboard things like **“this is a new message,” “here is when I sent it,” and “I have received this many messages from you.”**

It does **not** send fighter names, positions, damage, stocks, moves, hitboxes, match state, or controller inputs. The example application number is just a configurable demo value. None of the transmitted fields changes gameplay or tells a fighter what to do.

A useful mental picture: the Switch and computer are periodically exchanging tiny numbered postcards. The postcard has a few network-measurement numbers in fixed slots; it is not a recording of the game.

## What is sent from the Switch to the computer?

Once a desktop has contacted the Switch and claimed the connection, the Switch sends a 64-byte UDP datagram at the configured target rate. Each datagram contains these seven 64-bit unsigned integer fields:

| Field | What it means in everyday terms | Technical meaning / how it is used |
|---|---|---|
| `sender_session_identifier` | “Which run of AutoSmash sent this?” | A nonzero identifier created when the Switch networking worker starts. It lets the receiver distinguish a restarted sender from the previous run. It is not a player or console account ID. |
| `sender_packet_sequence_number` | “Which postcard number is this?” | Increases for each successfully sent Switch datagram, starting at 1. The computer can compare numbers to spot missing, repeated, or out-of-order arrivals. A gap is evidence of a skipped sequence number, not proof that the network permanently lost a packet. |
| `sender_monotonic_timestamp_microseconds` | “How long had this run been active when I sent it?” | Elapsed microseconds on the Switch worker's monotonic clock. It is not the date or time of day, and it should not be compared directly with the computer's clock. It is used for round-trip timing when the same value comes back in an acknowledgement. |
| `acknowledged_peer_packet_sequence_number` | “The latest computer message number I have seen is…” | Copies the newest accepted computer sequence number. This is an acknowledgement-like signal; it does not cause old datagrams to be resent. |
| `echoed_peer_monotonic_timestamp_microseconds` | “Here is the computer's send-time value I am echoing back.” | Copies the timestamp from the latest accepted computer datagram. The computer can use its own original timestamp to measure a round trip. The Switch also matches echoed Switch timestamps against its small timing history to calculate its displayed round-trip sample. |
| `sender_received_packet_count` | “How many valid computer messages has this Switch worker accepted?” | A running count of accepted computer datagrams in this worker session. It describes the Switch's receive side; it is not the computer's count and does not count game events. |
| `example_application_value` | “Here is the demo number configured for this installation.” | An application placeholder, defaulting to `42`. It can be changed in the Switch startup config. It is not derived from Smash and is not interpreted as a gameplay value. |

All integer fields are encoded in **big-endian** byte order, so the desktop can decode them consistently regardless of its CPU architecture. The packet also has a short `ASMS` marker, a protocol version, a sender-role byte, and reserved bytes. Those identify the packet format and direction; they are not extra game data.

### The demo value is not match telemetry

The Switch reads settings at startup from `sd:/ultimate/autosmash/config.toml`. For example:

```toml
outgoing_packets_per_second=100
example_application_value=42
overlay_controller_player_index=0
```

`example_application_value` is the only application/demo payload value in this starter. If it says `42`, the Switch sends the number 42 in that packet slot. It does not mean 42 percent, 42 damage, player 42, or any other Smash statistic. Changing it only changes the demo field sent to the desktop.

The desktop also sends its own `example_application_value` field. The value shown by the Switch overlay as **Incoming example** is the latest accepted value from the computer, not a value sampled from the game.

## What the dashboard/overlay numbers refer to

The on-screen card is a network status panel. These labels describe the transport connection, not the current match:

| Overlay label | What it tells you |
|---|---|
| **Peer** | The local computer address currently leased as the other end of the stream. It is shown as waiting when no computer heartbeat has claimed the connection. |
| **Send rate target** | The configured target number of outgoing Switch packets per second. The default is 100. This is a schedule target, not a promise that the network delivered exactly that many packets each second. Allowed settings are 1–1000. |
| **Sent** | Datagrams the local socket reported accepting for send. This does **not** prove the computer received them. |
| **Received** | Valid computer datagrams accepted by this Switch worker session. |
| **Last receive** | Time elapsed since the Switch last accepted a computer packet. If the desktop stops sending for about three seconds, its peer lease expires and the Switch waits for a new heartbeat. |
| **Round trip** | The latest matched timing sample, in milliseconds, measured using the Switch's own monotonic clock. It is a send-and-return time, not one-way latency. It appears as waiting until a matching echo comes back. |
| **Jitter** | The absolute change in the latest round-trip measurement compared with the previous matched one. For example, if round trip changes from 8 ms to 11 ms, the displayed jitter sample is 3 ms. It is a simple variation measure, not a full statistical network-jitter calculation. |
| **Observed gaps** | The total number of sequence numbers skipped between newer computer packets seen by the Switch. This suggests missing arrivals, but packet reordering or other network effects mean it should not be treated as a definitive loss count. |
| **Reordered/duplicate** | Valid computer packets whose sequence number is equal to or older than the latest one already processed. These count as accepted traffic, but are not used as the newest data sample. |
| **Rejected** | Packets ignored because they were malformed, had the wrong direction/version/size, came from an unapproved address or port, or otherwise failed validation. |
| **Incoming example** | The latest `example_application_value` accepted from the desktop. It is demo/application data, not game state. |
| **Status** | A brief network-worker state such as waiting for a desktop heartbeat or streaming in both directions. |

The overlay refreshes its shared metrics periodically, while the transport runs independently. Hiding the card with the configured controller's physical **Minus** button hides only the display; it does not stop the network worker. The button is sampled for the visibility toggle and is not transmitted as gameplay input.

## Which libraries and system APIs make this work?

There are a few separate pieces, each with a different job:

- **Skyline (`skyline` crate)** loads this plugin into Smash Ultimate and invokes its startup entry point. In other words, it is the Switch mod/plugin framework that gets AutoSmash running. It is **not** the protocol that sends the diagnostic numbers.
- **Rust standard library UDP sockets (`std::net::UdpSocket`)** do the actual packet sending and receiving. The code binds a Switch-side UDP mailbox on port **4244** and sends to the computer's port **4245**. UDP is a lightweight message transport: it does not establish a reliable ordered stream or automatically resend dropped messages.
- **`nnsdk`** provides Nintendo Switch SDK bindings used here for Switch-specific socket error reporting, and for reading the physical Minus button/controller state used to hide or show the overlay. It does not provide Smash match telemetry in this code.
- **`imgui-api` (optional `switch-overlay` feature)** connects the plugin to an ImGui drawing host so it can display the network status card. It is for presentation, not for sending packets. A headless build can still run the UDP transport without this overlay feature.
- **The small `protocol` module in this project** defines the 64-byte packet layout, byte order, protocol version, and sender roles. It is project code rather than a separate third-party networking library.

The stream is intended for the local network: the Switch socket uses a TTL of 1, and the transport accepts a private IPv4 computer address on the expected port. That is a routing/peer restriction, not encryption. The packet format described here should therefore be understood as diagnostic local-network traffic, not as a secure channel for secrets.

## Bottom line

**What is AutoSmash sending live from Smash?** In the current implementation, no live Smash or fighter values. It sends network-health bookkeeping plus a configurable demo integer. The live numbers correlate to **message order, sender run identity, elapsed sender time, acknowledgements, and packet counts**. They are useful for confirming that the Switch and desktop can see each other and for estimating round-trip timing—but they do not describe what is happening in a match.
