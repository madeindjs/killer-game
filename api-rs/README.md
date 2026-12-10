# Killer Game API — Rust edition

A rewrite of the [Node API](../api) with [Laravel for Rust](https://docs.rs/laravel-rust/latest/laravel/)
(`laravel-rust` 0.3, built on Axum and Tokio), made just for the fun of it. It serves the same HTTP
contract, so the frontend and the e2e suite run against either backend.

## Running

```bash
pnpm --filter @killer-game/api-rs dev   # migrate, then serve on :3001 with ../api/db/dev.sqlite3
pnpm --filter @killer-game/api-rs test  # cargo test
```

Or with Cargo directly (see `.env.example` for the variables Laravel reads):

```bash
cargo run -- migrate --force
cargo run                      # serve
cargo run -- route:list        # list routes
```

Requires Rust 1.99+ and a C toolchain (libwebp is compiled from source).

## Sharing the database with the Node API

Both APIs use the same SQLite schema. The single Rust migration
(`database/migrations/0001_01_01_000000_baseline_knex_schema.rs`) creates the tables Knex builds, with
`IF NOT EXISTS`, so it is a no-op on an existing database and leaves `knex_migrations` untouched.
Rust keeps its own bookkeeping in a `migrations` table.

- Run only **one** API per database file at a time: SSE subscribers and presence live in memory,
  and two writers can hit `SQLITE_BUSY`.
- Schema changes must be written in both stacks while they coexist.
- `created_at`/`updated_at` keep their `CURRENT_TIMESTAMP` defaults, and kills store ISO strings,
  so rows look the same whichever API wrote them.

## Layout

| Path | What it holds |
| --- | --- |
| `src/app.rs` | Application configuration: migrations, services, routes, middleware, errors |
| `src/routes/api.rs` | Every route, mapped to its handler |
| `src/http/handlers/` | One module per resource (`games`, `game_players`, `player_kills`, ...) |
| `src/actions/` | Domain operations: create games, the player chain, kills, payments |
| `src/models/` | `Game`, `Player`, `Payment` (`#[model]`) |
| `src/services/` | Event bus, presence, SSE feed, Stripe, ntfy, avatar resizing |
| `src/mcp/` | The `/mcp` Model Context Protocol endpoint (rmcp) |
| `tests/` | `#[laravel::test]` feature tests, ported from the Node suite |

## Differences from the Node API

- `avatar_image` always serializes as a boolean (the Node API leaked the raw buffer for admins).
- `GameUpdated` events after a payment carry the sanitized game (no private token).
- Swagger UI at `/docs` loads its assets from a CDN; the spec is at `/docs/json`.
- Health check at `/up`.
