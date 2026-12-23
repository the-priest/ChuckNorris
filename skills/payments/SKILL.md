---
name: payments
description: "Take money online reliably with Stripe, PayPal or a local provider: checkout, webhooks, subscriptions, refunds, taxes. Use when an app or site should charge people."
license: MIT
metadata:
  title: Taking payments
  group: code
  credit: Chuck
  hint: Stripe, webhooks, subscriptions
  when: payment/payments/pay with/checkout/stripe/paypal/credit card/card payments/sepa/klarna/billing/subscription payments/subscriptions + @make/on my site/integrate/in my app/webhook/accept/take/let people/let customers/twice/refund/people pay/customers pay, stripe webhook, accept payments
---

# Taking payments

**Card data never touches your server.** The provider's own checkout page (Stripe Checkout, PayPal, Mollie, Paddle) or its embedded fields. That saves the security audit, brings Apple Pay, SEPA and 3-D Secure along, and is done in an hour.

Which one? Stripe or Mollie: you're the seller and see to VAT yourself. **Paddle, Lemon Squeezy: they are the seller** and pay the tax in every country, for a bigger share: restful for software sold worldwide. A single thing, now and then: a payment link, no code at all. Look up fees and countries, they change.

## What has to be right

1. **The price comes from your server**, from the product's id. Never the amount from the browser.
2. **The webhook decides, not the "thank you" page.** People close the tab after paying; others open the address without paying.
   - Check the signature, over the *raw* body, before parsing.
   - Answer 200 at once, work after that.
   - **It comes twice, late and out of order.** Write the event's id into a table with `UNIQUE`, in the same transaction as what it causes. When in doubt, fetch the present state from the provider.
3. **Idempotency key** for everything that moves money, made from the order (`order-812-charge`), so that a second click or a retry doesn't charge twice.
4. Amounts in the smallest unit as whole numbers, with their currency. Not every currency has two decimals (JPY: none).
5. The order has states (`open → paid → delivered → refunded`) and only the allowed steps between them.
6. A daily comparison: what does the provider say was paid, what do we? Differences go to a person.

## Subscriptions

Leave as much as possible to the provider: its customer portal for card change, invoices, cancelling. Cases to handle: trial ends, card fails (it tries again; tell people, keep access a few days), cancelled but paid until the end of the month, plan changed in the middle, refund, chargeback. Access hangs on one function `has_access(user)`, not on scattered checks. **Cancelling must be as easy as signing up**: in the EU and elsewhere that is law.

## Law, in short

Full price with tax before the button; button that says "Order and pay" (EU); right to withdraw, and the waiver for digital goods; invoice with the required details; VAT of the customer's country for digital goods in the EU (OSS). Terms and imprint. You're not a tax adviser: say what has to be cleared up with one.

## Test

In test mode, with the provider's test cards: paid; declined; 3-D Secure passed, failed, window closed; webhook sent twice (`stripe trigger`, `stripe listen --forward-to localhost:3000/webhook`, "resend"); webhook before the redirect; server down while it comes; double click; refund full and partial; subscription through time (test clocks).

Keys: test and live apart, live only on the server and via ```secret```. The first real payment is one of your own, for a small amount, then refund it. Before going live show the user a list of what still needs *them*: account verified, bank, tax number.
