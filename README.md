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

## Philosophy

### The Problem with Navigation

Traditional business apps force users to learn a navigation hierarchy. "Where do I find overdue invoices? Is it Reports → Accounts Receivable → Aging? Or Customers → Filter → Payment Status?"

Users build mental maps of your menu structure. New users are slow. Power users memorize paths. Everyone suffers when you reorganize.

### The Smart Launcher Approach

**Let users describe what they want, not where it lives.**

Instead of teaching users your information architecture, meet them where they are:

- "overdue invoices" → finds them, wherever they live
- "john smith" → customer record, their orders, their tickets
- "order 4521" → the order, plus actions you can take on it

The launcher becomes a **universal entry point**. Users don't navigate *to* things—they summon them.

### Learning, Not Configuration

Most search systems require careful tuning: boost factors, synonyms, relevance rules. Smart Launcher takes a different approach: **watch and learn**.

Every interaction teaches the system:

| Signal | What It Means | How It's Used |
|--------|---------------|---------------|
| Search → Click | "This result was relevant" | Boost similar results |
| Page visit | "User cares about this entity" | Include in recent items |
| Click patterns | "A usually leads to B" | Predict and prefetch B |
| Role behavior | "Sales reps search leads" | Role-based relevance |
| Time patterns | "Monday = approvals" | Temporal suggestions |

After a week of use, the launcher knows:
- Your sales team wants leads first, support wants tickets
- Monday mornings everyone checks pending approvals
- When someone views a customer, they usually check orders next

No configuration required. It just gets smarter.

### Speed as a Feature

A command palette that takes 500ms to respond trains users not to use it. Smart Launcher is designed for **sub-100ms responses**:

| Component | Target | Approach |
|-----------|--------|----------|
| Intent detection | <1ms | FST pattern matching, not ML inference |
| Full-text search | <5ms | Tantivy in-memory index |
| SQL fallback | <100ms | pg_trgm indexes, query timeout |
| Ranking | <2ms | Preloaded signals from Redis |

Speed isn't just nice—it changes behavior. When search is instant, users search instead of navigate.

### Progressive Disclosure

The launcher meets users at their level:

1. **Just type** - Works like any search box
2. **See suggestions** - Zero-state shows recent + relevant items
3. **Learn shortcuts** - `>` prefix for commands, `/action` grammar
4. **Discover power** - Deep paths, entity actions, bulk operations

New users get value immediately. Power users discover depth over time.

---

## Quick Start

### Prerequisites

- Rust 1.75+
- PostgreSQL 14+ with `pg_trgm` extension
- Redis 6+ (for adaptive learning signals)

### Build

```bash
git clone https://github.com/luxiumdigital/smart-launcher.git
cd smart-launcher

# Build all crates
cargo build --release

# Run tests
cargo test
```

### Project Structure

```
smart-launcher/
├── crates/
│   ├── core/           # Module traits, auth, permissions
│   ├── search/         # Tantivy full-text search engine
│   ├── launcher/       # Main launcher: intent, ranking, handlers
│   └── nlu/            # AI command parsing (LLM providers, actions)
├── web/                # React component library
│   └── src/
│       ├── smart-launcher.tsx    # Main command palette
│       ├── components/           # Animation & UI components
│       │   ├── ekg-waveform.tsx  # Animated waveform charts
│       │   ├── pulse-indicator.tsx # Status indicators
│       │   ├── glass-card.tsx    # Glassmorphism cards
│       │   └── nl-command-panel.tsx # AI command interface
│       └── styles/               # CSS variables for theming
└── examples/
    └── crm/            # Reference implementation (property mgmt)
```

### Basic Integration

```rust
use launcher::{SearchRegistry, create_state};
use axum::Router;
use std::sync::Arc;

// Register your search providers
let mut registry = SearchRegistry::new();
registry.register(Arc::new(YourProductProvider::new()));
registry.register(Arc::new(YourOrderProvider::new()));

// Create launcher state and router
let state = create_state(db_pool, registry).await;
let launcher_router = launcher::router().with_state(state);

// Mount at /api/launcher
let app = Router::new()
    .nest("/api/launcher", launcher_router);
```

---

## How It Works

### Intent Detection

When a user types "show overdue invoices", the launcher doesn't do keyword search. It understands *intent*:

```rust
use launcher::intent::analyze_query;

let analysis = analyze_query("show overdue invoices");
// Intent::Search {
//   entity_type: Some(Invoice),
//   filters: vec![Filter::Status("overdue")],
//   confidence: 0.94
// }

let analysis = analyze_query("new customer acme");
// Intent::Create {
//   entity_type: Customer,
//   prefill: Some("acme"),
//   confidence: 0.89
// }

let analysis = analyze_query("go to settings");
// Intent::Navigate {
//   destination: Settings,
//   confidence: 0.97
// }
```

This happens in <1ms using finite state transducers (FST)—no ML models, no network calls.

### Federated Search

Your data lives in different places: customers in Postgres, documents in S3, tickets in a SaaS API. Smart Launcher searches them all in parallel:

```rust
use launcher::search::{SearchProvider, SearchRegistry, SearchResult};
use launcher::error::LauncherError;

struct CustomerProvider { pool: PgPool }

#[async_trait]
impl SearchProvider for CustomerProvider {
    fn module_id(&self) -> &'static str { "customers" }

    fn entity_types(&self) -> Vec<String> {
        vec!["customer".into(), "contact".into()]
    }

    async fn search(
        &self,
        pool: &PgPool,
        scope_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        // Your search logic here
        sqlx::query_as!(...)
            .fetch_all(pool)
            .await
    }
}

// Register multiple providers
let mut registry = SearchRegistry::new();
registry.register(Arc::new(CustomerProvider::new(pool.clone())));
registry.register(Arc::new(OrderProvider::new(pool.clone())));
registry.register(Arc::new(TicketProvider::new(api_client.clone())));

// Search all in parallel (500ms timeout per provider)
let results = registry.search_all(&pool, "tenant-123", "acme", 10).await;
```

If one provider is slow or fails, the others still return results. Users always get *something* fast.

### Adaptive Ranking

Raw search results aren't enough. The *order* matters. Smart Launcher ranks results using multiple signals:

```
Final Score = weighted sum of:

  Frecency (40%)      - Recent + frequent access (Firefox-style decay)
  Text Match (25%)    - Exact > prefix > contains > fuzzy
  Role Relevance (12%) - Sales sees leads, support sees tickets
  Trending (8%)       - Popular across the organization
  Session Context (10%) - Related to current activity
  Temporal (5%)       - Time-of-day patterns
```

These weights are starting points. The system learns adjustments per-user:

```rust
// User type bias: ±30% adjustment based on what user usually searches
// If a user searches "customer" entities 80% of the time,
// customer results get boosted for them

// Sequence prediction: +15% boost for predicted next entity
// If users typically go Customer → Order → Invoice,
// seeing a customer boosts orders in the next search
```

### Command Injection

When search results aren't great, the launcher suggests actions:

```
Query: "xyzzy"
Results: [Customer(score: 0.31)]  ← Low confidence

Response includes:
  ⚡ Create Customer    "Add new customer record"
  ⚡ Search Help        "Tips for finding records"
```

Commands are filtered by user permissions—users only see actions they can take.

---

## Industry Examples

Smart Launcher adapts to any domain. Here's what queries look like across industries:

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

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│                           Smart Launcher                                 │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  ┌──────────────┐   ┌──────────────┐   ┌────────────────────────────┐   │
│  │    Intent    │   │    Search    │   │    Adaptive Learning       │   │
│  │   Detection  │   │   Registry   │   │                            │   │
│  ├──────────────┤   ├──────────────┤   ├────────────────────────────┤   │
│  │ FST patterns │   │ Pluggable    │   │ User type biases (Redis)   │   │
│  │ Entity       │   │ providers    │   │ Sequence prediction        │   │
│  │ extraction   │   │ Parallel     │   │ Role-aggregated weights    │   │
│  │ <1ms         │   │ w/ timeout   │   │ Property/org trending      │   │
│  └──────────────┘   └──────────────┘   └────────────────────────────┘   │
│         │                  │                        │                    │
│         └──────────────────┼────────────────────────┘                    │
│                            │                                             │
│                   ┌────────▼────────┐                                    │
│                   │  Multi-Signal   │                                    │
│                   │    Ranking      │                                    │
│                   └────────┬────────┘                                    │
│                            │                                             │
│              ┌─────────────┼─────────────┐                               │
│              │             │             │                               │
│              ▼             ▼             ▼                               │
│        ┌──────────┐  ┌──────────┐  ┌──────────┐                          │
│        │ Tantivy  │  │   SQL    │  │   Your   │                          │
│        │  Index   │  │ + pg_trm │  │ Provider │                          │
│        │  <5ms    │  │  <100ms  │  │          │                          │
│        └──────────┘  └──────────┘  └──────────┘                          │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

### Crate Structure

| Crate | Purpose |
|-------|---------|
| `crates/core` | Module traits, authentication, permissions, event bus |
| `crates/search` | Tantivy wrapper, schema management, query parsing |
| `crates/launcher` | Intent detection, ranking, handlers, adaptive learning |
| `crates/nlu` | AI command parsing, LLM provider abstraction, action execution |

### NLU (Natural Language Understanding)

The NLU crate enables AI-powered command interfaces:

```rust
use nlu::{ActionRegistry, ProviderRegistry, ParseResponse};

// Register your LLM provider (Claude, OpenAI, Ollama)
let mut providers = ProviderRegistry::new();
providers.register(Arc::new(ClaudeProvider::new(api_key)));

// Register your domain actions
let mut actions = ActionRegistry::new();
actions.register(Arc::new(CreateOrderAction));
actions.register(Arc::new(SendEmailAction));

// Parse natural language commands
let parsed: ParseResponse = provider.parse_command(
    system_prompt,
    "Send a reminder to customer John about invoice 4521"
).await?;

// Execute the action plan
for step in parsed.plan.steps {
    let action = actions.get(&step.action_id)?;
    let result = action.execute(&step.params, &context, &pool).await?;
}
```

---

## Frontend Integration

React components are included in `/web`. See [web/README.md](web/README.md) for full documentation.

```tsx
import { SmartLauncherProvider } from '@smart-launcher/react';

function App() {
  return (
    <SmartLauncherProvider
      config={{
        endpoint: '/api/launcher',
        onNavigate: (href) => router.push(href),
      }}
    >
      <YourApp />
    </SmartLauncherProvider>
  );
}

// Cmd+K / Ctrl+K opens the launcher
```

Features:
- Keyboard navigation (↑↓ to select, ↵ to confirm, esc to close)
- Zero-state suggestions before typing
- Deep paths to drill into entity sub-views
- Action grammar with visual feedback
- Dark mode support
- Fully customizable styling

> **Note**: The npm package isn't published yet. For now, copy the components from `/web` into your project.

---

## API Reference

### HTTP Endpoints

| Method | Path | Purpose |
|--------|------|---------|
| GET | `/search` | Main search with intent detection |
| GET | `/suggestions` | Zero-state recent + suggested items |
| GET | `/suggest-params` | Autocomplete for command parameters |
| POST | `/select` | Record selection for learning |
| POST | `/access` | Record entity access |
| POST | `/command-executed` | Track command usage |
| POST | `/reindex` | Rebuild Tantivy index |
| GET | `/index-status` | Check index health |
| POST | `/sync-entity` | Update single entity in index |
| GET | `/ws` | WebSocket for prefetch |

### Search Request

```
GET /api/launcher/search?q=acme&property_id=123&limit=10

Response:
{
  "results": [
    {
      "id": "cust-456",
      "type": "customer",
      "title": "Acme Corp",
      "subtitle": "Enterprise · 12 orders",
      "icon": "building",
      "href": "/customers/cust-456",
      "score": 0.95,
      "match_reason": "exact",
      "deep_paths": [
        { "label": "Orders", "path": "?tab=orders", "icon": "package" },
        { "label": "Invoices", "path": "?tab=invoices", "icon": "file-text" }
      ]
    }
  ],
  "commands": [
    {
      "id": "new-customer",
      "label": "New Customer",
      "icon": "plus",
      "href": "/customers/new"
    }
  ],
  "meta": {
    "query": "acme",
    "duration_ms": 23,
    "total": 5,
    "personalized": true,
    "detected_intent": {
      "type": "search",
      "entity_type": "customer",
      "confidence": 0.91
    }
  }
}
```

---

## Performance

| Component | Target | Implementation |
|-----------|--------|----------------|
| Intent detection | <1ms | FST pattern matching (O(n) on query length) |
| Tantivy search | <5ms | In-memory inverted index, lazy-built per tenant |
| SQL fallback | <100ms p95 | pg_trgm + GIN indexes |
| Provider timeout | 500ms | Partial results returned if providers slow |
| Zero-state | <50ms | Redis-cached suggestions |
| Ranking | <2ms | Preloaded signals, no DB calls during ranking |

---

## Tech Stack

| Dependency | Purpose |
|------------|---------|
| [axum](https://github.com/tokio-rs/axum) | HTTP server + WebSocket |
| [tantivy](https://github.com/quickwit-oss/tantivy) | Full-text search (Lucene-like, pure Rust) |
| [fst](https://github.com/BurntSushi/fst) | Finite state transducers for intent matching |
| [sqlx](https://github.com/launchbadge/sqlx) | Compile-time checked SQL queries |
| [redis](https://github.com/redis-rs/redis-rs) | Adaptive learning signals + caching |
| [nom](https://github.com/rust-bakery/nom) | Parser combinators for action grammar |
| [tokio](https://github.com/tokio-rs/tokio) | Async runtime |

---

## Roadmap

### Stable
- [x] Federated search with provider pattern
- [x] FST-based intent detection (<1ms)
- [x] Tantivy full-text integration with lazy indexing
- [x] Adaptive ranking with Redis signals
- [x] Sequence prediction (A → B navigation patterns)
- [x] Role-based relevance weighting
- [x] Command injection when results are weak
- [x] React component library
- [x] WebSocket prefetch

### In Progress
- [x] Configuration-driven entity types (string-based, not enums)
- [x] Generic provider examples moved to examples/
- [x] NLU crate for AI-powered commands
- [ ] Plugin system for custom commands

### Planned
- [ ] Publish to crates.io
- [ ] npm package for React components
- [ ] Embedding-based semantic search option
- [ ] A/B testing framework for ranking weights
- [ ] Analytics dashboard for search quality

---

## Implementation Guide

To integrate Smart Launcher with your application, you need to implement a few domain-specific components. Here's what requires your code:

### Required: Search Providers

Search providers tell the launcher how to find your entities. Implement `SearchProvider` for each entity type:

```rust
use launcher::{SearchProvider, SearchResult, LauncherError};
use async_trait::async_trait;

#[derive(Debug)]
struct CustomerProvider;

#[async_trait]
impl SearchProvider for CustomerProvider {
    fn module_id(&self) -> &'static str { "customers" }
    fn entity_types(&self) -> Vec<String> { vec!["customer".into()] }

    async fn search(
        &self,
        pool: &PgPool,
        scope_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        // Your SQL query with pg_trgm similarity
        let results = sqlx::query_as!(
            CustomerRow,
            r#"SELECT id, name, email FROM customers
               WHERE org_id = $1 AND name % $2
               ORDER BY similarity(name, $2) DESC
               LIMIT $3"#,
            scope_id, query, limit as i64
        )
        .fetch_all(pool)
        .await?;

        Ok(results.into_iter().map(|c| {
            SearchResult::new(&c.id, "customer", &c.name, format!("/customers/{}", c.id))
                .with_subtitle(c.email)
                .with_icon("user")
        }).collect())
    }
}
```

### Optional: Tantivy Indexing

For fast full-text search, implement the Tantivy indexing stubs:

```rust
// In your application code, extend TantivyService:
impl TantivyService {
    pub async fn index_scope_custom(
        &self,
        pool: &PgPool,
        scope_id: &str,
    ) -> Result<usize, LauncherError> {
        // Clear existing index
        self.clear_scope(scope_id)?;

        // Fetch your entities
        let customers = sqlx::query_as!(...)
            .fetch_all(pool)
            .await?;

        // Convert to documents
        let docs: Vec<Document> = customers.iter().map(|c| {
            Document::new("customer", &c.id, &c.name, format!("/customers/{}", c.id))
                .with_subtitle(c.email.clone())
        }).collect();

        let count = self.index_documents(scope_id, docs)?;
        self.mark_indexed(scope_id);
        Ok(count)
    }
}
```

### Optional: Entity Relationships (Prefetch)

For smart prefetching of related entities, implement `get_related_entities`:

```rust
// In prefetch/relationships.rs or your application:
pub async fn get_related_entities(
    pool: &PgPool,
    scope_id: &str,
    entity_type: &str,
    entity_id: &str,
) -> Vec<SearchResult> {
    match entity_type {
        "customer" => {
            // Fetch related orders, tickets, etc.
            let orders = sqlx::query_as!(...)
                .fetch_all(pool)
                .await
                .unwrap_or_default();

            orders.into_iter().map(|o| {
                make_related_result(o.id, "order", o.number, None, "package",
                    format!("/orders/{}", o.id), "customer_orders")
            }).collect()
        }
        _ => vec![]
    }
}
```

### Optional: NLU Actions

For AI-powered commands, implement actions:

```rust
use nlu::{ActionExecutor, ActionResult, ExecutionContext, ParamDefinition, ParamType};

struct SendReminderAction;

#[async_trait]
impl ActionExecutor for SendReminderAction {
    fn id(&self) -> &'static str { "invoices.send_reminder" }
    fn name(&self) -> &'static str { "Send Payment Reminder" }
    fn description(&self) -> &'static str { "Send a payment reminder email" }

    fn required_params(&self) -> Vec<ParamDefinition> {
        vec![ParamDefinition {
            name: "invoice_id".into(),
            param_type: ParamType::EntityRef { entity_type: "invoice".into() },
            required: true,
            description: "Invoice to remind about".into(),
            default_value: None,
        }]
    }

    async fn execute(
        &self,
        params: &serde_json::Value,
        context: &ExecutionContext,
        pool: &PgPool,
    ) -> NluResult<ActionResult> {
        let invoice_id = params["invoice_id"].as_str().unwrap();
        // Send the reminder...
        Ok(ActionResult::success("Reminder sent"))
    }
}
```

### Database Tables

The launcher expects these tables for tracking user behavior (create via migration):

```sql
-- Search selection history (for frecency)
CREATE TABLE launcher_searches (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL,
    scope_id TEXT NOT NULL,
    query TEXT NOT NULL,
    selected_id TEXT,
    selected_type TEXT,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Entity access history (for suggestions)
CREATE TABLE launcher_access_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL,
    scope_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    access_type TEXT NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes for performance
CREATE INDEX idx_launcher_searches_user ON launcher_searches(user_id, scope_id, created_at DESC);
CREATE INDEX idx_launcher_access_user ON launcher_access_log(user_id, scope_id, created_at DESC);
CREATE INDEX idx_launcher_access_entity ON launcher_access_log(entity_type, entity_id, scope_id);
```

---

## Status

**Production-extracted.** Smart Launcher powers search in a production business application handling thousands of daily searches. We're generalizing it into a standalone library.

The core (intent detection, federated search, adaptive ranking) is stable and battle-tested. We're working on making configuration more flexible and removing domain-specific assumptions.

## Contributing

Contributions welcome! Areas where help is especially useful:

- **Provider examples** for different databases/services
- **Intent patterns** for new domains
- **Frontend components** for other frameworks (Vue, Svelte)
- **Documentation** and tutorials

## License

MIT OR Apache-2.0
