---
name: auth
description: "Add sign-in, sessions and rights to an app without the classic holes: passwords, passkeys, Google sign-in, tokens, reset mails. Use for anything with login, users or roles."
license: MIT
metadata:
  title: Sign-in and accounts
  group: code
  credit: Chuck
  hint: login, sessions, OAuth, roles
  when: login/log in/sign in/sign up/signup/registration/user accounts/authentication/oauth/jwt/session/sessions/single sign on/sso/roles/permissions + add/@make/to my website/to my app/to the app/with google/with github/secure/implement/for my, passwords + store/hash/of my users, sign in with, password reset, jwt/oauth/session/sessions/login/logins/2fa/single sign on/sso/passkeys + expires/expire/logged out/add/implement/build/token/users/refresh/app/backend
---

# Sign-in and accounts

**Don't write it yourself if you needn't.** The framework's own (Django, Rails, Laravel, ASP.NET Identity), a tried library (Auth.js, Better Auth, Passport, Authlib, Lucia's guide), or a service or server (Keycloak, Authentik, Clerk, Supabase, Auth0). Homemade crypto and homemade tokens: never. Look up the library's present state before you choose.

First: who signs in, how many, what's at stake? For an inner circle a magic link or "Sign in with Google" is enough, and there are no passwords to lose.

## Passwords

- Stored with **argon2id** (or scrypt, bcrypt with cost 12+), the library's own salt. Never SHA-256, never "encrypted".
- At least 8, better 12 characters, up to 128, all characters allowed, pasting allowed. Check against known leaked ones (Have I Been Pwned, k-anonymity). No rules about special characters, no forced change.
- Same answer for "no such user" and "wrong password", about the same time. Slow down after failures: per account **and** per address, without locking people out for ever.
- Passkeys (WebAuthn) as the better way beside it.

## Sessions

- For a website: a random id in a cookie, `HttpOnly; Secure; SameSite=Lax; Path=/`, name with `__Host-`. The session itself is on the server and can be ended there. **A new id at sign-in**, all others ended when the password changes.
- JWT only where several services must check without asking: short (5 to 15 minutes), algorithm fixed, `iss`, `aud`, `exp` checked; refresh tokens used once and then replaced. Not in `localStorage`: any foreign script reads that.
- CSRF: `SameSite`, plus a token or a check of `Origin` for everything that changes something. No changes by GET.

## Sign in with Google and others

Authorization code **with PKCE**, `state` and `nonce` checked, redirect addresses exact, client secret only on the server. Remember people by `sub` + issuer, **not by mail address**. Link with an existing account only when the mail is verified *and* they sign in there first: otherwise somebody takes over accounts.

## Reset and confirm

Random token (32 bytes), stored hashed, once, 30 minutes. "If there is an account, a mail is on its way." After it: end all sessions, tell them by mail. The address in the link comes from the settings, not from the `Host` header.

## May they?

Signed in isn't the same as allowed. **Check at every request, on the server, with the object**: `WHERE id = ? AND owner_id = ?`. Changing the number in the address is the most common hole there is. Refuse by default. Roles few and in one place. Hiding the button isn't protection. Write down who changed what in things that matter.

## Test it

Write these as tests: another user's id; signed out; ordinary user on the admin's address; old session after a password change; token used twice; expired; altered; sign-in 50 times wrong; `?next=https://evil.example`; two accounts with `A@x.com` and `a@x.com`. Then ```skill security-review```.
