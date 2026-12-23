---
name: email-delivery
description: "Send mail from an app or domain so that it arrives and isn't spam: SPF, DKIM, DMARC, confirmation and reset mails, newsletters by law. Use when mails land in spam or an app must send them."
license: MIT
metadata:
  title: Mails that arrive
  group: code
  credit: Chuck
  hint: SPF, DKIM, not landing in spam
  when: spf/dkim/dmarc, mails/emails/mail/email + land in spam/go to spam/in the spam folder/dont arrive/not arriving/never arrive/bounce/blacklisted, confirmation email/confirmation mail/transactional email/transactional mails/order confirmation/welcome email, send + email/mail/emails/mails + when someone/when somebody/from my app/from the app/from my server/signs up/automatically
---

# Mails that arrive

## Look at the domain

```bash
d=example.com; dig +short TXT $d | grep spf; dig +short TXT _dmarc.$d; dig +short MX $d; for s in default google s1 s2 k1 mail selector1; do dig +short TXT $s._domainkey.$d | cut -c1-60; done
```

And at one mail that went wrong: "Show original" says `spf=`, `dkim=`, `dmarc=` pass or fail. That tells more than any guess.

## The three records

- **SPF**: *one* TXT record listing who may send: `v=spf1 include:_spf.google.com include:sendgrid.net ~all`. Two such records count as none; at most ten look-ups.
- **DKIM**: a signature, set up at **each** service that sends for you (mailbox, shop, newsletter, app). The service names the records.
- **DMARC**: `_dmarc` TXT `v=DMARC1; p=none; rua=mailto:dmarc@example.com`. The visible From domain has to match SPF or DKIM. Read the reports for two weeks, then `p=quarantine`, then `reject`.

Google, Yahoo and Microsoft demand all three from people who send much, one-click unsubscribe, and under 0.3 % complaints. DNS takes up to a day or as long as the old TTL.

## Who sends

**Not your own server**: a fresh address of a hosting firm has no name yet, and port 25 is often closed. A sending service (Postmark, Resend, Brevo, Mailgun, Amazon SES) through its API, or the normal mailbox by SMTP for a handful a day. Newsletters and important mails from different subdomains (`news.`, `mail.`), so that one doesn't spoil the other. Start slowly with a new domain.

## In the app

- Send from a **queue**, not while the page waits; repeat with pauses; each mail once (its own key).
- Handle bounces and complaints by webhook: never write there again.
- Text and HTML, the text really readable. HTML for mail is of yesterday: tables, inline CSS, 600 px, no JavaScript. MJML or React Email write it. Dark mode, pictures blocked: is it still understood?
- Subject says what it is. Sender is a person or name they know, with an address that takes answers, no `noreply` if it can be helped.
- Links to your own domain, no shorteners. Names from users escaped; no line breaks in header fields.
- In tests nothing leaves: Mailpit catches it (`docker run -p 8025:8025 -p 1025:1025 axllent/mailpit`).

## By law (EU and similar)

Advertising only to people who said yes, confirmed by a click in a mail (double opt-in), with date and wording kept. Unsubscribe with one click, no sign-in (`List-Unsubscribe` and `List-Unsubscribe-Post` headers). Postal address in it. Bought lists: no, and they ruin the domain too. Order mails need no consent, but no advertising in them either.

## Check

Send to Gmail, Outlook, a local provider and mail-tester.com (they send it a mail, you ```fetch``` the result). All three "pass"? In the inbox? Blocklists: `mxtoolbox.com/blacklists`. If it's fine technically and still in spam, it's the content or the reputation: write to people who want it, less often.
