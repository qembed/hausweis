# ADR-0011: Frontend на Dominator и FRP

- Статус: Принято

## Решение

Три отдельные Rust/WASM SPA используют Dominator и futures-signals в FRP парадигме. Факты хранятся в Mutable/MutableVec/MutableBTreeMap, derived values — signals; mirrored derived state и imperative DOM mutation запрещены.

Pure model/rules/routes отделены от state, view и owned async effects. URL — единственный источник истины для route. Каждая SPA владеет собственным state и route tree; общими могут быть design tokens, low-level widgets и generated contracts.

Подробные нормативные правила закреплены в `docs/frontend-dominator-frp.md` и исходном FRP_DOMINATOR_RULES_3.md.
