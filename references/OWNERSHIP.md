# Ownership and release

The part of a driver that is wrong most often, and the one with the worst symptom: a light that nobody can use until somebody pulls its plug.

## The rule

From the first packet that *could* make the light yours, until you *know* that it is free, the light is reserved. `Ok` from `close` or `release` ends that. Nothing
else does: no timeout, no dropped object, no closed window.

| You have | Answer |
| --- | --- |
| an explicit confirmation of the light or the service | `Ok` |
| proof that no request was ever sent | `Ok` |
| proof that everything that could hold it is gone: your own socket, the device, this run of the service | `Ok` |
| a time after which the *protocol* guarantees that the light lets go, counted from the last thing you sent | `Ok` |
| no answer, an answer without the state, the end of your own monitoring | error |
| "not connected", while your request to connect is still open somewhere | error |
| your own timeout | error |

After an error the light is quarantined: the reason is shown, `release` is called again after 1, 2, 4 … 60 seconds, and nobody can connect to this endpoint, neither
the same entry nor another spelling nor another driver. Other lights are not affected (G). An error is therefore cheap, and a wrong `Ok` is expensive.

## Requests outlive futures

```text
driver:   OPEN ───────►  (cancelled here)          CLOSE ──►
network:        ···············►
light:                          opens a session!
```

The scheduler may drop `connect` at any `await`. What you already sent goes on. So:

1. **Remember before you send.** Keep the attempt in the driver, not in the future or the connection.
2. **End by name.** Choose an identifier for the attempt yourself, if the protocol allows it, so that you can end a session whose confirmation you never saw.
3. **Ask for the end, then wait for the answer to exactly that question.** Discard older answers.
4. **Expect the late success.** If a request can still succeed after you said goodbye, the light needs a rule against it, or you have to wait for the outcome of
   the request and end what it did.

In the [example](../example/src/driver.rs) these are `holds`, `token`, `end_session` and rule 3 of its [protocol](../example/PROTOCOL.md).

## Who can hold a light without you

| Holder | Typical for | What you need |
| --- | --- | --- |
| your own socket or handle | UDP without sessions, serial ports, USB | closing it is enough |
| the light itself | protocols with sessions or leases | its confirmation, or its guaranteed timeout |
| a system service | Bluetooth, vendor daemons | its explicit report that the device is disconnected |
| a thread in a blocking call | libraries without asynchronous interface | the end of that call |

A service is the hardest case. Its answer to "disconnect" is not the state. Its answer to "connect" may come after your library forgot the question. A restart
of the service ends its requests, but only if you can tell one run from the next.

## Structure that works

- One function ends a session and confirms it. `close` and `release` both use it, and it can be called again at any time.
- The connection ends its tasks in `Drop`, without waiting. The driver keeps what must survive.
- A keep-alive task that outlives its connection holds the light forever. Test it.
- The wait for a lost answer must be much longer than the slowest honest answer. Otherwise a slow light looks like a lossy network, and gets
  more work exactly when it has no room.

## Questions before you write `connect`

1. What is the first thing that could reserve the light?
2. Who holds it then, and who can say that it ended?
3. Can that success arrive after I gave up?
4. Does the light let go by itself? After what time, and what restarts that time?
5. What do I know if nobody answers any more?

If question 2 has no answer, the honest result of `release` is an error, and the user sees the reason.
