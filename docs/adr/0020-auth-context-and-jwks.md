# ADR-0020: общий auth-context и Ed25519 JWKS

- **Статус:** Принято
- **Дата:** 2026-12-12

## Решение
1. `hausweis-auth-context` реализует строгую EdDSA/Ed25519 JWT verification и возвращает `VerifiedActorContext`.
2. Принимаются только OKP/Ed25519 signing keys; алгоритм фиксирован на EdDSA. Algorithm fallback запрещён.
3. Проверяются signature, kid, iss, aud, exp, nbf и непустой sub.
4. Identity публикует публичные ключи в JWKS. PKCS#8 private key хранится в secret manager и никогда не публикуется.
5. Claims содержат минимальный actor context; tenant и policy_version — hints, не замена ACL.
6. Каждый сервис использует verifier до защищённого use case; Gateway не освобождает backend от повторной проверки.

## Ограничения baseline
Реализуются библиотека verifier и JWKS endpoint. Выпуск access JWT, refresh handlers, online JWKS cache/автоматизация ротации и обязательное подключение middleware к каждому будущему RPC handler остаются следующими вертикальными задачами. Текущие scaffold RPC handlers не являются production authentication flow.
