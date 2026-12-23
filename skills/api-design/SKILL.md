---
name: api-design
description: Design an API that callers can't easily misuse and that can grow without breaking. Use when creating or changing REST or GraphQL endpoints, a library's functions or a webhook.
license: MIT
metadata:
  title: API design
  group: code
  credit: Addy Osmani (api-and-interface-design)
  files: openapi.yaml, openapi.yml, openapi.json
  when: design an api, api design, graphql schema, webhook design, library interface, design a rest api, design the api, design the endpoints, write an openapi, api/endpoints/endpoint/rest + design/look like/structure for/should look/new/version/plan/graphql, endpoints/endpoint/routes/rest/graphql/json + how should/what should/look/named/name/structured/versioning + for/be/like/we
---

# API design

What callers can see, they will rely on, also what you never promised: order, error texts, timing. So show little, and mean it.

## First the contract, then the code

1. Who calls it, to do what? Write the three most important calls as the caller would, with their answers.
2. Write down the contract: types or OpenAPI, errors, limits. Let the user look at it before you build it.
3. Look at the API that is there. The same names, the same shape of errors, the same way of paging win over what would be nicer.

## REST

- Things, not verbs: `GET /orders`, `POST /orders`, `PATCH /orders/{id}`, `GET /orders/{id}/items`. An action that is no thing: `POST /orders/{id}/cancel`.
- `GET` never changes anything. `PUT` and `DELETE` twice is the same as once. For `POST` that costs something, take an `Idempotency-Key`.
- Answers: 200, 201 with `Location`, 204; 400 can't be read, 401 who are you, 403 not allowed, 404 (also for what they may not know about), 409 conflict, 422 not valid, 429 with `Retry-After`; 5xx is your fault.
- One shape for all errors: `{"error": {"code": "coupon_expired", "message": "…", "details": …}}`. The code is for programs and never changes; the message is for people.
- Lists are always paged from the start, with a cursor, a highest page size and a fixed order. Always an object `{"items": […], "next": …}`, never a bare array: nothing can be added to that.
- Times in ISO 8601 with UTC, money as an integer of the smallest unit with its currency, ids as strings.

## So that it can't be used wrongly

- Different things have different types: `UserId` isn't `OrderId`. No two booleans in a row: `{notify: true}`.
- What can't be together can't be said: a tagged union instead of five optional fields.
- Check input at the border, once, all errors together. Inside, trust the types.
- Good defaults: the simplest call does the right thing. Dangerous things have long names.

## So that it can grow

- New fields are optional. Never change the meaning or type of one, never take one away: a new one beside it.
- Something has to go: announce it, mark it, measure who still uses it, then remove it.
- Webhooks: signed, with an id and a time, sent again when they fail, and may arrive twice or out of order. Say so.

## Done when

The contract is written down, there is a test for each error, someone could use it from the docs alone, and the example calls really run.
