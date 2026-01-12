# @smart-launcher/react

React components for Smart Launcher - an adaptive command palette for business applications.

## Installation

```bash
npm install @smart-launcher/react
# or
pnpm add @smart-launcher/react
# or
yarn add @smart-launcher/react
```

## Quick Start

```tsx
import { SmartLauncherProvider } from '@smart-launcher/react';
import { useRouter } from 'next/navigation'; // or your router

function App() {
  const router = useRouter();

  return (
    <SmartLauncherProvider
      config={{
        endpoint: '/api/launcher',
        scopeId: 'org-123',           // Optional: scope searches to an org/tenant
        scopeParam: 'organization_id', // Optional: query param name for scope
        onNavigate: (href) => router.push(href),
      }}
    >
      <YourApp />
    </SmartLauncherProvider>
  );
}
```

Press `Cmd+K` (Mac) or `Ctrl+K` (Windows) to open.

## Components

### SmartLauncherProvider

Wraps your app and handles keyboard shortcuts.

```tsx
<SmartLauncherProvider
  config={{
    endpoint: '/api/launcher',
    scopeId: 'tenant-123',
    scopeParam: 'tenant_id',
    placeholder: 'Search customers, orders...',
    onNavigate: (href) => router.push(href),
    onSelect: (item) => analytics.track('search_select', item),
    classNames: {
      backdrop: 'bg-black/60',
      dialog: 'max-w-xl',
    },
  }}
>
  {children}
</SmartLauncherProvider>
```

### HeroSearch

A prominent search trigger for dashboards/landing pages.

```tsx
import { HeroSearch } from '@smart-launcher/react';

function Dashboard() {
  return (
    <HeroSearch
      title="What are you looking for?"
      subtitle="Search customers, orders, or type > for commands"
    />
  );
}
```

### useLauncher

Programmatically control the launcher.

```tsx
import { useLauncher } from '@smart-launcher/react';

function Header() {
  const { openLauncher } = useLauncher();

  return (
    <button onClick={openLauncher}>
      Search...
    </button>
  );
}
```

## API Contract

Your backend should implement these endpoints:

### GET /search

```
GET /api/launcher/search?q=acme&organization_id=123

Response:
{
  "results": [
    {
      "id": "cust-456",
      "type": "customer",
      "title": "Acme Corp",
      "subtitle": "Enterprise · 12 orders",
      "icon": "user",
      "href": "/customers/cust-456",
      "score": 0.95,
      "match_reason": "exact"
    }
  ],
  "commands": [
    {
      "id": "new-customer",
      "label": "New Customer",
      "description": "Create a new customer record",
      "icon": "plus",
      "href": "/customers/new",
      "shortcut": "N"
    }
  ],
  "meta": {
    "query": "acme",
    "duration_ms": 23,
    "total": 5,
    "personalized": true
  }
}
```

### GET /suggestions

Zero-state suggestions (before user types).

```
GET /api/launcher/suggestions?organization_id=123

Response:
{
  "recent": [...],
  "suggested": [...],
  "quick_actions": [...]
}
```

### POST /select

Record selection for adaptive learning.

```
POST /api/launcher/select
{
  "query": "acme",
  "selected_id": "cust-456",
  "selected_type": "customer",
  "result_count": 5
}
```

## Styling

The components use Tailwind CSS classes. Override with `classNames`:

```tsx
<SmartLauncherProvider
  config={{
    classNames: {
      backdrop: 'bg-black/80',
      dialog: 'rounded-3xl border-2 border-blue-500',
      input: 'text-xl',
      list: 'max-h-[500px]',
      item: 'rounded-lg',
      footer: 'bg-blue-50',
    },
    // ...
  }}
/>
```

## Dark Mode

Components respect `dark:` Tailwind variants. Add `class="dark"` to your html/body.

## Custom Icons

Pass your own icon components:

```tsx
import { Building, ShoppingCart } from 'lucide-react';

<SmartLauncherProvider
  config={{
    icons: {
      customer: Building,
      order: ShoppingCart,
    },
    // ...
  }}
/>
```

## License

MIT
