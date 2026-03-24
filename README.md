# rustredis

A tiny Redis-like server in Rust for learning purposes.

## What it does

- Listens on `127.0.0.1:6379`
- Accepts a subset of the Redis RESP protocol
- Supports `PING`, `ECHO`, `SET`, and `GET`
- Stores data in-memory only

## Run it

```bash
cargo run
```

If port `6379` is already taken, run it on another address:

```bash
RUSTREDIS_ADDR=127.0.0.1:6380 cargo run
```

Then connect with `redis-cli`:

```bash
redis-cli -p 6379
PING
SET greeting hello
GET greeting
ECHO hi
```

Or if you started it on `6380`:

```bash
redis-cli -p 6380
```

## Notes

- This is intentionally small and single-node.
- Values are UTF-8 strings.
- Data is lost when the process exits.
- The next useful steps are command parsing cleanup, expirations, persistence, and concurrent test coverage.
