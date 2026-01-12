# Smart Launcher

**The command palette your business app deserves.**

Smart Launcher is a Spotlight/Alfred-style search and command system that learns from how your users work. Built in Rust for speed, designed for any business domain.

```
┌─────────────────────────────────────────────────────────────────────────┐
│  ⌘K  Smart Launcher                                                     │
├─────────────────────────────────────────────────────────────────────────┤
│  show overdue invoices                                                  │
├─────────────────────────────────────────────────────────────────────────┤
│  📄 INV-2024-0892    Acme Corp · $12,450 · 15 days overdue              │
│  📄 INV-2024-0847    GlobalTech · $8,200 · 8 days overdue               │
│  📄 INV-2024-0831    StartupXYZ · $3,100 · 3 days overdue               │
│  ──────────────────────────────────────────────────────────────────     │
│  ⚡ Send Payment Reminder    Bulk action for selected                   │
│  ⚡ Generate Aging Report    Export overdue summary                     │
└─────────────────────────────────────────────────────────────────────────┘
        │                              │                        │
   Natural language              Federated search          Contextual
   intent detection              across your data          commands
```

## Why Smart Launcher?

Your users shouldn't need to memorize your navigation. They should just say what they want.

| What Users Type | What They Get |
|-----------------|---------------|
| `"john smith"` | Customer record, recent orders, support tickets |
| `"order 4521"` | Order details + quick actions (refund, track, resend) |
| `"new invoice"` | Create invoice form, pre-filled from context |
| `"overdue this week"` | Filtered list + bulk action commands |

### It Learns

Every search, every click teaches the system:

- **Sales rep searches "leads" 50x/day?** → Leads appear first for them
- **Support team always goes Order → Customer → Ticket?** → Predict and prefetch
- **Monday mornings everyone checks "pending approvals"?** → Surface it automatically

## Industry Examples

### E-Commerce

```
"order 4521"           → Order #4521 + [Refund] [Track] [Resend Email]
"john@gmail returns"   → Customer John's return requests
"low stock"            → Products below threshold + [Create PO] [Notify Vendor]
">new product"         → Create product wizard
"shipped yesterday"    → Orders with tracking, grouped by carrier
```

### Healthcare / Clinics

```
"patient martinez"     → Patient record + [Schedule] [Message] [Prescriptions]
"appointments tomorrow"→ Tomorrow's schedule, sorted by time
"lab results pending"  → Patients awaiting results + [Send Results] [Call]
">new appointment"     → Booking flow with availability check
"dr chen schedule"     → Provider's calendar + open slots
```

### Logistics / Warehousing

```
"container MSKU-4829"  → Container status + location + contents
"delayed shipments"    → Late deliveries + [Contact Carrier] [Notify Customer]
"bin A-42"             → Inventory in location + recent picks
">receive shipment"    → Receiving workflow
"driver john routes"   → Driver's assigned routes + completion status
```

### Professional Services

```
"client acme corp"     → Client record + projects + invoices + contacts
"billable this week"   → Time entries ready to invoice + [Generate Invoice]
"project phoenix"      → Project dashboard + team + tasks + budget
">new time entry"      → Quick time logging
"proposals pending"    → Unsigned proposals + [Send Reminder] [Clone]
```

### Property Management

```
"unit 204"             → Unit details + residents + lease + maintenance
"vacant units"         → Available inventory + [Schedule Showing] [List]
"maintenance urgent"   → Priority work orders + [Assign] [Escalate]
">new lease"           → Lease creation workflow
"expiring next month"  → Leases ending soon + [Renew] [Notice]
```

## Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Smart Launcher                               │
├─────────────────────────────────────────────────────────────────────┤
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────────────────┐  │
│  │   Intent    │    │   Search    │    │   Adaptive Learning     │  │
│  │  Detection  │    │  Registry   │    │                         │  │
│  ├─────────────┤    ├─────────────┤    ├─────────────────────────┤  │
│  │ FST-based   │    │ Pluggable   │    │ User type biases        │  │
│  │ NLP parser  │    │ providers   │    │ Sequence prediction     │  │
│  │ <1ms        │    │ Parallel    │    │ Role-based weights      │  │
│  │             │    │ Timeout     │    │ Property/org trending   │  │
│  └─────────────┘    └─────────────┘    └─────────────────────────┘  │
│         │                  │                       │                 │
│         └──────────────────┼───────────────────────┘                 │
│                            │                                         │
│                   ┌────────┴────────┐                                │
│                   │  Ranked Results │                                │
│                   │  + Commands     │                                │
│                   └─────────────────┘                                │
└─────────────────────────────────────────────────────────────────────┘
                              │
              ┌───────────────┼───────────────┐
              │               │               │
              ▼               ▼               ▼
        ┌──────────┐   ┌──────────┐   ┌──────────┐
        │ Tantivy  │   │   SQL    │   │  Your    │
        │ (<5ms)   │   │  + trgm  │   │ Provider │
        └──────────┘   └──────────┘   └──────────┘
```

## Features

### Intent Detection

Natural language → structured intent in <1ms using finite state transducers:

```rust
use smart_launcher::intent::analyze_query;

let intent = analyze_query("show overdue invoices");
// Intent::Search {
//   entity_type: Some(Invoice),
//   filters: vec![Filter::Status("overdue")],
//   confidence: 0.94
// }

let intent = analyze_query("new customer acme");
// Intent::Create {
//   entity_type: Customer,
//   prefill: Some("acme"),
//   confidence: 0.89
// }
```

### Federated Search

Register providers for each entity type. Launcher searches them in parallel:

```rust
use smart_launcher::search::{SearchProvider, SearchRegistry, SearchResult};

struct CustomerProvider { /* your db pool */ }

#[async_trait]
impl SearchProvider for CustomerProvider {
    fn name(&self) -> &'static str { "customers" }

    fn entity_types(&self) -> &[&str] {
        &["customer", "contact", "lead"]
    }

    async fn search(&self, ctx: &SearchContext, query: &str) -> Result<Vec<SearchResult>> {
        // Your search logic - SQL, Elasticsearch, whatever
        let customers = sqlx::query_as!(...)
            .fetch_all(&self.pool)
            .await?;

        Ok(customers.into_iter().map(|c| SearchResult {
            id: c.id.to_string(),
            entity_type: "customer".into(),
            title: c.name,
            subtitle: Some(c.email),
            href: format!("/customers/{}", c.id),
            score: 1.0,
            ..Default::default()
        }).collect())
    }
}

// Register providers
let registry = SearchRegistry::new()
    .register(CustomerProvider::new(pool.clone()))
    .register(OrderProvider::new(pool.clone()))
    .register(InvoiceProvider::new(pool.clone()));

// Search all at once (parallel, with timeout)
let results = registry.search_all(ctx, "acme corp", 10).await?;
```

### Adaptive Ranking

Results improve based on user behavior:

```rust
// Base ranking weights
Recency:           25%   // Recently accessed items score higher
Frequency:         15%   // Frequently accessed items score higher
Text match:        25%   // Prefix > contains > fuzzy
Role relevance:    12%   // Sales sees leads first, support sees tickets
Trending:           8%   // Popular across the organization
Session context:   10%   // Related to current activity
Temporal:           5%   // Time-of-day patterns

// Learned adjustments (per-user)
Type bias:        ±30%   // User's entity type preferences
Sequence boost:   +15%   // Predicted next navigation
```

### Command Injection

When search results aren't great, suggest relevant actions:

```
Query: "xyzzy"
Results: [Customer(score: 0.31)]  ← Below threshold

Injected:
  ⚡ Create Customer    "Add new customer record"
  ⚡ Search Help        "Tips for finding records"
```

### Predictive Prefetch

WebSocket connection predicts and prefetches related entities:

```typescript
// User views Customer "Acme Corp"
// → Launcher prefetches their recent orders, contacts, invoices
// → Next search has instant results from cache
```

## Performance

| Component | Target | How |
|-----------|--------|-----|
| Intent detection | <1ms | FST pattern matching (O(n) on query length) |
| Tantivy search | <5ms | In-memory inverted index |
| SQL fallback | <100ms p95 | pg_trgm + GIN indexes |
| Zero-state | <50ms | Redis-cached suggestions |
| Ranking | <2ms | Preloaded signals from Redis |

## Tech Stack

| Crate | Why |
|-------|-----|
| [`axum`](https://github.com/tokio-rs/axum) | Async HTTP + WebSocket, tower middleware |
| [`tantivy`](https://github.com/quickwit-oss/tantivy) | Lucene-like full-text search, pure Rust |
| [`fst`](https://github.com/BurntSushi/fst) | Finite state transducers for intent matching |
| [`nom`](https://github.com/rust-bakery/nom) | Parser combinators for action grammar |
| [`sqlx`](https://github.com/launchbadge/sqlx) | Compile-time checked SQL |
| [`redis`](https://github.com/redis-rs/redis-rs) | Adaptive signals + caching |
| [`tokio`](https://github.com/tokio-rs/tokio) | Async runtime |

## Frontend

React components included in `/web`:

```tsx
import { SmartLauncher, SmartLauncherProvider } from '@smart-launcher/react';

// Add to your layout
function App() {
  return (
    <SmartLauncherProvider
      endpoint="/api/launcher"
      onNavigate={(href) => router.push(href)}
    >
      <YourApp />
    </SmartLauncherProvider>
  );
}

// Cmd+K / Ctrl+K automatically opens the launcher
// Or trigger programmatically:
const { openLauncher } = useLauncher();
```

Features:
- **Animated modal** with spring physics (Framer Motion)
- **Keyboard navigation** (↑↓ to select, ↵ to confirm, esc to close)
- **Deep paths** - expand results to see sub-navigation
- **Action chips** - visual feedback for parsed actions
- **Zero-state** - recent items + suggestions before typing
- **Prefetch integration** - WebSocket for predictive caching

## Roadmap

### Done

- [x] Federated search with provider pattern
- [x] FST-based intent detection (<1ms)
- [x] Tantivy full-text integration
- [x] Adaptive ranking with Redis signals
- [x] Sequence prediction (A → B navigation patterns)
- [x] Role-based relevance weighting
- [x] Command fallback injection
- [x] React component library
- [x] WebSocket prefetch

### In Progress

- [ ] Remove domain-specific coupling
- [ ] Configuration-driven entity types
- [ ] Generic provider examples
- [ ] Plugin system for commands

### Planned

- [ ] Publish to crates.io
- [ ] npm package for React components
- [ ] Embedding-based semantic search
- [ ] A/B testing for ranking weights
- [ ] Analytics dashboard

## Status

**Extracting from production.** Smart Launcher powers search in a production business application. We're generalizing it into a standalone library.

The core (intent detection, search registry, adaptive ranking) is stable. Provider implementations are being made generic.

Star the repo to follow progress.

## License

MIT OR Apache-2.0
