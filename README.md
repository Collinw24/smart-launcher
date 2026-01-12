# Smart Launcher

**An agentic, learning command palette for Rust applications.**

Smart Launcher is a Spotlight/Alfred-style search system that learns from user behavior. It combines federated search, natural language intent detection, and adaptive ranking to surface the right result before you finish typing.

```
┌──────────────────────────────────────────────────────────┐
│  ⌘K                                                      │
├──────────────────────────────────────────────────────────┤
│  > show vacant units                                     │
├──────────────────────────────────────────────────────────┤
│  ⬡ Unit 204        Building A · Vacant     ← 0.95       │
│  ⬡ Unit 308        Building B · Vacant     ← 0.87       │
│  ⬡ Unit 102        Building A · Vacant     ← 0.82       │
│  ─────────────────────────────────────────              │
│  ⚡ Create Unit     Add new unit            ← fallback   │
└──────────────────────────────────────────────────────────┘
        ↑                    ↑                    ↑
   FST intent          SQL + Tantivy        Adaptive
   detection           federated search     ranking
```

## Why Smart Launcher?

Most search boxes are dumb. Type a query, get results sorted by text match. Smart Launcher is different:

| Traditional Search | Smart Launcher |
|-------------------|----------------|
| Text matching only | Intent detection + text matching |
| Static ranking | Learns from every interaction |
| Single data source | Federated across providers |
| Returns results | Returns results + suggests actions |

## Features

### Intent Detection (FST-based, <1ms)

Natural language queries parsed in constant time using finite state transducers:

```rust
"show vacant units"  →  Intent::Search {
                          entity_type: Unit,
                          filters: [Vacant]
                        }

"new pass for 204"   →  Intent::Create {
                          entity_type: Pass,
                          target: Unit("204")
                        }
```

### Adaptive Ranking

The launcher learns from implicit signals:

| Signal | Weight | How It Learns |
|--------|--------|---------------|
| Recency | 25% | Tracks last access time |
| Frequency | 15% | Counts access per entity |
| Role relevance | 12% | Aggregates team patterns |
| Trending | 8% | Decays popularity scores |
| Sequence prediction | +15% boost | Predicts next navigation |
| User type bias | ±30% | Learns entity preferences |

```rust
// After selecting "Unit 204" from search:
// - Unit type bias: +0.05 (you like units)
// - Shown alternatives: -0.01 each (you didn't pick them)
// - Sequence: Person → Unit (you often go to units after people)
// - Trending: Unit 204 score bumped for property
```

### Federated Search

Pluggable providers search in parallel with timeout handling:

```rust
#[async_trait]
pub trait SearchProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn entity_types(&self) -> &[EntityType];

    async fn search(
        &self,
        ctx: &SearchContext,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>>;
}

// Registry searches all providers concurrently
let results = registry.search_all(ctx, "john", 10).await?;
```

### Tantivy Integration

Optional sub-5ms full-text search with fuzzy matching:

```rust
// Index entities
tantivy.index_property(property_id, entities).await?;

// Search with automatic fallback
let results = tantivy.search(property_id, "john", 10)?;
// Returns in <5ms, falls back to SQL if index missing
```

### Command Fallback

When search results score poorly, inject relevant commands:

```
Query: "xyzzy"
Results: [Person(score: 0.31), Unit(score: 0.28)]  // Below 0.4 threshold

Injected: [
  Command("Create Person", matches: "person"),
  Command("Create Unit", matches: "unit")
]
```

## Architecture

```
                    ┌─────────────────────────────────┐
                    │        Smart Launcher           │
                    └─────────────────────────────────┘
                                   │
        ┌──────────────────────────┼──────────────────────────┐
        │                          │                          │
        ▼                          ▼                          ▼
┌───────────────┐        ┌─────────────────┐        ┌─────────────────┐
│    Intent     │        │     Search      │        │    Adaptive     │
│   Detection   │        │    Registry     │        │    Learning     │
├───────────────┤        ├─────────────────┤        ├─────────────────┤
│ FST patterns  │        │ Provider trait  │        │ Redis signals   │
│ Entity extract│        │ Parallel search │        │ Feedback loop   │
│ Confidence    │        │ Timeout handling│        │ Sequence pred   │
└───────────────┘        └─────────────────┘        └─────────────────┘
        │                          │                          │
        │              ┌───────────┴───────────┐              │
        │              │                       │              │
        │              ▼                       ▼              │
        │      ┌─────────────┐        ┌─────────────┐        │
        │      │   Tantivy   │        │  SQL + trgm │        │
        │      │   (<5ms)    │        │  (<100ms)   │        │
        │      └─────────────┘        └─────────────┘        │
        │                                                     │
        └─────────────────────┬───────────────────────────────┘
                              │
                              ▼
                    ┌─────────────────┐
                    │  Ranked Results │
                    │  + Commands     │
                    └─────────────────┘
```

## Performance

| Component | Target | Achieved |
|-----------|--------|----------|
| Intent detection | <1ms | ✓ FST O(n) |
| Tantivy search | <5ms | ✓ In-memory index |
| SQL search | <100ms P95 | ✓ pg_trgm + GIN |
| Zero-state | <50ms | ✓ Redis cache |
| Adaptive ranking | <2ms | ✓ Preloaded signals |

## Tech Stack

| Crate | Purpose |
|-------|---------|
| [`axum`](https://github.com/tokio-rs/axum) | Async HTTP + WebSocket |
| [`tantivy`](https://github.com/quickwit-oss/tantivy) | Full-text search engine |
| [`nom`](https://github.com/rust-bakery/nom) | Parser combinators for grammar |
| [`fst`](https://github.com/BurntSushi/fst) | Finite state transducers |
| [`sqlx`](https://github.com/launchbadge/sqlx) | Async Postgres with compile-time checks |
| [`redis`](https://github.com/redis-rs/redis-rs) | Adaptive signal storage |
| [`tokio`](https://github.com/tokio-rs/tokio) | Async runtime |

## Roadmap

### Phase 1: Foundation ✓

- [x] `SearchProvider` trait for federated search
- [x] `SearchRegistry` with parallel execution
- [x] Tantivy full-text integration
- [x] FST-based intent detection
- [x] Entity extraction from queries

### Phase 2: Intelligence ✓

- [x] Adaptive ranking with Redis signals
- [x] Implicit feedback processing
- [x] Sequence prediction (A → B patterns)
- [x] Role-based relevance weighting
- [x] Command fallback injection

### Phase 3: Standalone (In Progress)

- [ ] Remove application-specific coupling
- [ ] Generic provider implementations
- [ ] Configuration-driven entity types
- [ ] Plugin system for commands/settings
- [ ] Publish to crates.io

### Phase 4: Advanced

- [ ] WebSocket prefetch for predicted navigation
- [ ] Cross-session learning
- [ ] A/B testing for ranking weights
- [ ] Embedding-based semantic search

## Status

**Currently in extraction.** Smart Launcher was built inside a larger application and is being extracted into a standalone crate. The core architecture (search registry, intent detection, adaptive ranking) is stable and production-tested. Provider implementations are being generalized.

Watch this repo for updates or star it to show interest.

## License

MIT OR Apache-2.0
