# The Candela protocol

A fictional protocol for a fictional light bar. It exists only for this example and resembles no product on purpose. It is written the
way you should write down a real protocol before you implement it: every sentence is either a fact the driver relies on, or
marked as unknown.

## Transport

UDP, port 7414. A packet fits into one datagram. Datagrams can get lost, be delayed, arrive twice or in another order.

## Packet

Integers are big-endian.

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 2 | magic `43 4E` |
| 2 | 1 | kind |
| 3 | 1 | 0 |
| 4 | 4 | token: chosen by the client for one session; 0 in a search |
| 8 | 2 | sequence: chosen by the client; an answer repeats it |
| 10 | n | body |
| 10 + n | 2 | Fletcher-16 of everything before: low sum, then high sum, both modulo 255 |

A packet with a wrong magic, length or checksum is ignored by both sides.

| Kind | From | Body | Answer |
| --- | --- | --- | --- |
| 1 SEARCH | client, broadcast | none | HERE from every bar |
| 2 HERE | bar | serial number, 8 ASCII characters; points, 2 | |
| 3 OPEN | client | none | OPENED or BUSY |
| 4 OPENED | bar | points, 2; frames per second, 1; power, 1 | |
| 5 BUSY | bar | none | |
| 6 FRAME | client | green, red, blue for every point | TAKEN |
| 7 TAKEN | bar | free frame buffers, 1 | |
| 8 POWER | client | 0 or 1 | STATE |
| 9 STATE | bar | points, 2; power, 1 | |
| 10 KEEP | client | none | STATE |
| 11 CLOSE | client | none | CLOSED |
| 12 CLOSED | bar | none | |

## Rules

1. The bar serves one session at a time. OPEN from another client is answered with BUSY. OPEN with the token of the running session
   is answered with OPENED again.
2. A session ends with CLOSE, or when the bar received no valid packet of its client for **3 seconds**. The second rule needs no
   network, so it also holds for a bar nobody can reach.
3. CLOSE is answered with CLOSED, also if no such session exists. The bar remembers the token of every CLOSE for 10 seconds and ignores an
   OPEN with it. An OPEN that arrives after its CLOSE therefore opens nothing.
4. A frame must have exactly one color per point. Others are ignored and not answered. The bar has two frame buffers and answers
   TAKEN when a frame is on the light. A frame that finds no free buffer is lost without an answer.
5. Without a frame for 2 seconds the bar starts its own rainbow program. The end of a session does not change the picture before that.
6. POWER sets a state. Repeating it changes nothing. STATE reports the state after the command.
7. The number of points can change while a session is open, when somebody adds or removes a segment. The next STATE reports it.

## Example packets

Token `01020304`, sequence 5:

```text
OPEN    43 4E 03 00 01 02 03 04 00 05                    A3 A6
FRAME   43 4E 06 00 01 02 03 04 00 05  14 0A 1E          E2 21     one point, red 10, green 20, blue 30
```
